//! The Rhai engine, the host functions profiles are allowed to call, and
//! hook dispatch.
//!
//! Scripts get no ambient capabilities: a fresh [`rhai::Engine`] can compute
//! values and call the host functions registered here, nothing else. File
//! writes are buffered during the run and only handed to the [`OutputSink`]
//! once the script has finished, so a script that fails partway through
//! leaves nothing behind.

use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc};

use rhai::{Dynamic, Engine, Map, Scope};

use crate::fs::{OutputSink, WriteError};

/// The variables a hook is invoked with, keyed by the names declared in
/// `profile.toml`'s `[variables.*]` tables.
pub type Vars = BTreeMap<String, String>;

/// Verbatim files shipped alongside a profile script, keyed by their path
/// relative to the profile's `files/` directory.
///
/// Content a profile never computes — licence texts, a `.gitignore` — is
/// cheaper to keep as a real file than as a string literal inside a script.
/// Reading them off disk is `cratelier-source`'s job; by the time the
/// engine sees them they are already in memory.
pub type Assets = BTreeMap<String, String>;

/// One profile's executable content: its script plus the verbatim files
/// that script is allowed to copy.
#[derive(Debug, Default, Clone)]
pub struct Bundle {
    script: String,
    assets: Assets,
}

impl Bundle {
    /// A bundle with a script and no assets.
    pub fn new(script: impl Into<String>) -> Self {
        Self {
            script: script.into(),
            assets: Assets::new(),
        }
    }

    /// Add one verbatim file the script can reach via `asset(name)`.
    pub fn with_asset(mut self, name: impl Into<String>, contents: impl Into<String>) -> Self {
        self.assets.insert(name.into(), contents.into());
        self
    }

    /// The profile's script source.
    pub fn script(&self) -> &str {
        &self.script
    }

    /// The verbatim files this profile ships.
    pub fn assets(&self) -> &Assets {
        &self.assets
    }
}

/// Files a script asked to write, in the order it asked for them.
type WriteLog = Rc<RefCell<Vec<(PathBuf, String)>>>;

/// Ceilings applied to every script run so a malformed or hostile profile
/// fails instead of hanging the process.
const MAX_OPERATIONS: u64 = 10_000_000;
const MAX_CALL_LEVELS: usize = 64;
const MAX_STRING_SIZE: usize = 4 * 1024 * 1024;

/// Helpers in scope for every profile script. See `prelude.rhai`.
const PRELUDE: &str = include_str!("prelude.rhai");

/// Templates are long concatenation chains, so the default nesting limits
/// (64 at statement level, 32 inside a function) are far too tight here.
const MAX_EXPR_DEPTH: usize = 512;
const MAX_FUNCTION_EXPR_DEPTH: usize = 512;

/// Failure to compile or run a profile script.
#[derive(Debug)]
pub enum EngineError {
    /// The script is not valid Rhai.
    Compile(String),

    /// The script compiled but does not define the requested hook.
    MissingHook(String),

    /// The hook ran and raised an error.
    Script { hook: String, message: String },

    /// The script's writes were rejected by the sink.
    Write(WriteError),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Compile(e) => write!(f, "failed to compile profile script: {e}"),
            EngineError::MissingHook(hook) => {
                write!(f, "profile script defines no `{hook}()` hook")
            }
            EngineError::Script { hook, message } => {
                write!(f, "`{hook}()` failed: {message}")
            }
            EngineError::Write(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<WriteError> for EngineError {
    fn from(e: WriteError) -> Self {
        EngineError::Write(e)
    }
}

/// Compile an inline script and call one of its zero-argument functions.
///
/// This is the bare embedding path — no host functions, no variables, no
/// sink. Kept for tests that need to prove Rhai round-tripping in isolation.
pub fn run_inline(script: &str, fn_name: &str) -> Result<Dynamic, Box<rhai::EvalAltResult>> {
    let engine = Engine::new();
    let ast = engine
        .compile(script)
        .map_err(|e| Box::new(rhai::EvalAltResult::ErrorParsing(*e.0, e.1)))?;
    engine.call_fn(&mut Scope::new(), &ast, fn_name, ())
}

/// Run a profile chain's `generate(vars)` hook, writing whatever it emits
/// into `sink`.
///
/// `chain` is ordered root-first: the profile the user asked for is last,
/// its `extends` parent before it, and so on.
pub fn run_generate(
    chain: &[Bundle],
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    run_hook(chain, "generate", vars, sink)
}

/// Run one named hook of a profile chain against `sink`.
///
/// The hook runs on the most-derived profile that defines it; that
/// definition can delegate up the chain with `call_parent(vars)`. Nothing
/// reaches `sink` unless the whole run returns successfully.
pub fn run_hook(
    chain: &[Bundle],
    hook: &str,
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    if chain.is_empty() {
        return Err(EngineError::MissingHook(hook.to_string()));
    }

    // Host functions play no part in compilation, so one plain engine can
    // compile every level; the per-level engines below add the functions.
    let compiler = base_engine();

    // The prelude is compiled separately and merged, rather than prepended
    // to the source. Prepending would shift every line number in a compile
    // error, and a profile author debugging the wrong line is worse than
    // the duplication the prelude removes.
    let prelude = compiler.compile(PRELUDE).map_err(|e| {
        EngineError::Compile(format!("the cratelier prelude failed to compile: {e}"))
    })?;

    let mut asts = Vec::with_capacity(chain.len());
    for bundle in chain {
        let ast = compiler
            .compile(&bundle.script)
            .map_err(|e| EngineError::Compile(e.to_string()))?;

        // Merge order matters: the script comes second, so a profile that
        // defines its own `fence` keeps it.
        asts.push(prelude.merge(&ast));
    }
    let asts = Rc::new(asts);

    // A child's asset shadows its parent's under the same name, the same
    // way a child's hook shadows the parent's.
    let mut assets = Assets::new();
    for bundle in chain {
        assets.extend(bundle.assets.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    let level = nearest_definition(&asts, asts.len() - 1, hook)
        .ok_or_else(|| EngineError::MissingHook(hook.to_string()))?;

    let writes: WriteLog = Rc::new(RefCell::new(Vec::new()));
    call_level(&asts, level, hook, vars, &Rc::new(assets), &writes)?;

    flush(&writes, sink)
}

/// Run `hook` as defined at exactly this level of the chain.
fn call_level(
    asts: &Rc<Vec<rhai::AST>>,
    level: usize,
    hook: &str,
    vars: &Vars,
    assets: &Rc<Assets>,
    writes: &WriteLog,
) -> Result<(), EngineError> {
    let engine = build_engine_at(Rc::clone(writes), Rc::clone(assets), asts, level, hook);

    engine
        .call_fn::<Dynamic>(&mut Scope::new(), &asts[level], hook, (vars_map(vars),))
        // A hook's return value carries no meaning; its writes are the output.
        .map(|_| ())
        .map_err(|e| EngineError::Script {
            hook: hook.to_string(),
            message: e.to_string(),
        })
}

/// The deepest level at or below `from` that defines `hook`.
fn nearest_definition(asts: &[rhai::AST], from: usize, hook: &str) -> Option<usize> {
    (0..=from)
        .rev()
        .find(|&level| defines_hook(&asts[level], hook))
}

/// A Rhai engine with cratelier's resource ceilings applied and nothing
/// else — no host functions, no ambient capabilities.
fn base_engine() -> Engine {
    let mut engine = Engine::new();

    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(MAX_CALL_LEVELS);
    engine.set_max_string_size(MAX_STRING_SIZE);
    engine.set_max_expr_depths(MAX_EXPR_DEPTH, MAX_FUNCTION_EXPR_DEPTH);
    engine.disable_symbol("eval");

    // `core` never writes to the process's stdout — that's the CLI's job.
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});

    engine
}

/// A Rhai engine for one level of a profile chain: the host functions its
/// script may call, including a `call_parent` bound to that level.
fn build_engine_at(
    writes: WriteLog,
    assets: Rc<Assets>,
    asts: &Rc<Vec<rhai::AST>>,
    level: usize,
    hook: &str,
) -> Engine {
    let mut engine = base_engine();

    let copy_writes = Rc::clone(&writes);
    let parent_writes = Rc::clone(&writes);
    let stdlib_writes = Rc::clone(&writes);
    let parent_assets = Rc::clone(&assets);
    engine.register_fn("write_file", move |path: &str, contents: &str| {
        queue(&writes, path, contents.to_string())
    });

    // Verbatim files: `asset` reads one so a script can splice it into
    // something larger, `copy_asset` emits it unchanged.
    let read_assets = Rc::clone(&assets);
    engine.register_fn("asset", move |name: &str| lookup_asset(&read_assets, name));
    engine.register_fn("copy_asset", move |name: &str, dest: &str| {
        let contents = lookup_asset(&assets, name)?;
        queue(&copy_writes, dest, contents)
    });

    // Derived-variable transforms, so a script can turn `my-crate` into the
    // identifier and type-name forms it needs without reimplementing them.
    engine.register_fn("snake_ident", |value: &str| crate::vars::snake_ident(value));
    engine.register_fn("kebab_ident", |value: &str| crate::vars::kebab_ident(value));
    engine.register_fn("pascal_ident", |value: &str| {
        crate::vars::pascal_ident(value)
    });

    // Deprecated: `crate_ident` was the Rust-specific name for
    // `snake_ident`. Kept registered for one release so existing profiles
    // keep working. Remove it in the next breaking release.
    engine.register_fn("crate_ident", |value: &str| crate::vars::snake_ident(value));

    register_stdlib(&mut engine, stdlib_writes);

    // `call_parent(vars)` runs the nearest ancestor's version of the hook
    // this level is currently running, so a child can extend a parent
    // rather than replace it. The vars it passes need not be the ones it
    // received — augmenting them is how a child configures its parent.
    let parent_asts = Rc::clone(asts);
    let parent_hook = hook.to_string();
    engine.register_fn("call_parent", move |vars: Map| {
        let parent = level
            .checked_sub(1)
            .and_then(|below| nearest_definition(&parent_asts, below, &parent_hook))
            .ok_or_else(|| -> Box<rhai::EvalAltResult> {
                format!("`{parent_hook}()` has no parent definition to call").into()
            })?;

        call_level(
            &parent_asts,
            parent,
            &parent_hook,
            &vars_from_map(&vars),
            &parent_assets,
            &parent_writes,
        )
        .map_err(|e| -> Box<rhai::EvalAltResult> { e.to_string().into() })
    });

    engine
}

/// The standard library: the files nearly every project needs, so a
/// profile does not carry its own copy of the Apache licence.
///
/// See [`crate::stdlib`] for what each of these emits.
fn register_stdlib(engine: &mut Engine, writes: WriteLog) {
    /// Queue one stdlib-produced file. These paths are constants, so the
    /// guard cannot fire — routing through it anyway means there is exactly
    /// one way a file enters the write log.
    fn emit(writes: &WriteLog, path: &str, contents: String) {
        let _ = queue(writes, path, contents);
    }

    let mit = Rc::clone(&writes);
    engine.register_fn("write_mit_license", move |holder: &str| {
        emit(&mit, "LICENSE-MIT", crate::stdlib::mit_license(holder));
    });

    let apache = Rc::clone(&writes);
    engine.register_fn("write_apache_license", move || {
        emit(
            &apache,
            "LICENSE-APACHE",
            crate::stdlib::apache_license().to_string(),
        );
    });

    // The Rust-ecosystem default, and common enough elsewhere to be worth
    // one call rather than two.
    let dual = Rc::clone(&writes);
    engine.register_fn("write_dual_license", move |holder: &str| {
        emit(&dual, "LICENSE-MIT", crate::stdlib::mit_license(holder));
        emit(
            &dual,
            "LICENSE-APACHE",
            crate::stdlib::apache_license().to_string(),
        );
    });

    let ignore = Rc::clone(&writes);
    engine.register_fn("write_gitignore", move |language: &str| {
        let contents = crate::stdlib::gitignore(language)
            .map_err(|e| -> Box<rhai::EvalAltResult> { e.to_string().into() })?;
        emit(&ignore, ".gitignore", contents);
        Ok::<(), Box<rhai::EvalAltResult>>(())
    });

    let editorconfig = Rc::clone(&writes);
    engine.register_fn("write_editorconfig", move || {
        emit(
            &editorconfig,
            ".editorconfig",
            crate::stdlib::editorconfig().to_string(),
        );
    });

    engine.register_fn("indent", |text: &str, spaces: i64| {
        crate::stdlib::indent(text, spaces.max(0) as usize)
    });

    engine.register_fn("render", |template: &str, values: Map| {
        crate::stdlib::render(template, &vars_from_map(&values))
    });
}

/// Queue one file for writing, refusing any path that would land outside
/// the project being generated.
///
/// Every host function that emits a file goes through here, so the check
/// cannot be forgotten by whichever one is added next. Refusing at this
/// point rather than at the sink means the escaping path never enters the
/// write log at all — and since the log is only flushed on success, a
/// profile that tries this writes nothing whatsoever.
fn queue(writes: &WriteLog, path: &str, contents: String) -> Result<(), Box<rhai::EvalAltResult>> {
    let path = PathBuf::from(path);

    crate::fs::check_relative(&path)
        .map_err(|e| -> Box<rhai::EvalAltResult> { e.to_string().into() })?;

    writes.borrow_mut().push((path, contents));
    Ok(())
}

/// An asset's contents, or a script-visible error naming the one asked for.
fn lookup_asset(assets: &Assets, name: &str) -> Result<String, Box<rhai::EvalAltResult>> {
    assets
        .get(name)
        .cloned()
        .ok_or_else(|| format!("profile ships no asset named `{name}`").into())
}

/// Whether the compiled script defines a function with this name.
fn defines_hook(ast: &rhai::AST, hook: &str) -> bool {
    ast.iter_functions().any(|f| f.name == hook)
}

/// Variables as a Rhai map, so a hook can read `vars.project_name`.
fn vars_map(vars: &Vars) -> Map {
    vars.iter()
        .map(|(name, value)| (name.into(), Dynamic::from(value.clone())))
        .collect()
}

/// The reverse of [`vars_map`], for variables handed back from a script via
/// `call_parent`. Non-string values are stringified rather than dropped.
fn vars_from_map(map: &Map) -> Vars {
    map.iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

/// Hand the script's buffered writes to the sink, in the order requested.
fn flush(writes: &WriteLog, sink: &mut dyn OutputSink) -> Result<(), EngineError> {
    for (path, contents) in writes.borrow().iter() {
        sink.write(path, contents)?;
    }
    Ok(())
}
