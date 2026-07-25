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

/// Run a profile's `generate(vars)` hook, writing whatever it emits into
/// `sink`.
pub fn run_generate(
    bundle: &Bundle,
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    run_hook(bundle, "generate", vars, sink)
}

/// Run one named hook of a profile against `sink`.
///
/// Nothing reaches `sink` unless the hook returns successfully.
pub fn run_hook(
    bundle: &Bundle,
    hook: &str,
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    let writes: WriteLog = Rc::new(RefCell::new(Vec::new()));
    let engine = build_engine(Rc::clone(&writes), Rc::new(bundle.assets.clone()));

    let ast = engine
        .compile(&bundle.script)
        .map_err(|e| EngineError::Compile(e.to_string()))?;

    if !defines_hook(&ast, hook) {
        return Err(EngineError::MissingHook(hook.to_string()));
    }

    engine
        .call_fn::<Dynamic>(&mut Scope::new(), &ast, hook, (vars_map(vars),))
        // A hook's return value carries no meaning; its writes are the output.
        .map(|_| ())
        .map_err(|e| EngineError::Script {
            hook: hook.to_string(),
            message: e.to_string(),
        })?;

    flush(&writes, sink)
}

/// A Rhai engine with cratelier's host functions registered and its
/// resource ceilings applied.
fn build_engine(writes: WriteLog, assets: Rc<Assets>) -> Engine {
    let mut engine = Engine::new();

    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(MAX_CALL_LEVELS);
    engine.set_max_string_size(MAX_STRING_SIZE);
    engine.set_max_expr_depths(MAX_EXPR_DEPTH, MAX_FUNCTION_EXPR_DEPTH);
    engine.disable_symbol("eval");

    // `core` never writes to the process's stdout — that's the CLI's job.
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});

    let copy_writes = Rc::clone(&writes);
    engine.register_fn("write_file", move |path: &str, contents: &str| {
        writes
            .borrow_mut()
            .push((PathBuf::from(path), contents.to_string()));
    });

    // Verbatim files: `asset` reads one so a script can splice it into
    // something larger, `copy_asset` emits it unchanged.
    let read_assets = Rc::clone(&assets);
    engine.register_fn("asset", move |name: &str| {
        lookup_asset(&read_assets, name)
    });
    engine.register_fn("copy_asset", move |name: &str, dest: &str| {
        let contents = lookup_asset(&assets, name)?;
        copy_writes
            .borrow_mut()
            .push((PathBuf::from(dest), contents));
        Ok::<(), Box<rhai::EvalAltResult>>(())
    });

    // Derived-variable transforms, so a script can turn `my-crate` into the
    // identifier and type-name forms it needs without reimplementing them.
    engine.register_fn("crate_ident", |value: &str| crate::vars::crate_ident(value));
    engine.register_fn("pascal_ident", |value: &str| {
        crate::vars::pascal_ident(value)
    });

    engine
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

/// Hand the script's buffered writes to the sink, in the order requested.
fn flush(writes: &WriteLog, sink: &mut dyn OutputSink) -> Result<(), EngineError> {
    for (path, contents) in writes.borrow().iter() {
        sink.write(path, contents)?;
    }
    Ok(())
}
