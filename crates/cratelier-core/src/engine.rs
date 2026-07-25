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

/// Files a script asked to write, in the order it asked for them.
type WriteLog = Rc<RefCell<Vec<(PathBuf, String)>>>;

/// Ceilings applied to every script run so a malformed or hostile profile
/// fails instead of hanging the process.
const MAX_OPERATIONS: u64 = 10_000_000;
const MAX_CALL_LEVELS: usize = 64;
const MAX_STRING_SIZE: usize = 4 * 1024 * 1024;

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

/// Run a profile script's `generate(vars)` hook, writing whatever it emits
/// into `sink`.
pub fn run_generate(
    script: &str,
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    run_hook(script, "generate", vars, sink)
}

/// Run one named hook of a profile script against `sink`.
///
/// Nothing reaches `sink` unless the hook returns successfully.
pub fn run_hook(
    script: &str,
    hook: &str,
    vars: &Vars,
    sink: &mut dyn OutputSink,
) -> Result<(), EngineError> {
    let writes: WriteLog = Rc::new(RefCell::new(Vec::new()));
    let engine = build_engine(Rc::clone(&writes));

    let ast = engine
        .compile(script)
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
fn build_engine(writes: WriteLog) -> Engine {
    let mut engine = Engine::new();

    engine.set_max_operations(MAX_OPERATIONS);
    engine.set_max_call_levels(MAX_CALL_LEVELS);
    engine.set_max_string_size(MAX_STRING_SIZE);
    engine.disable_symbol("eval");

    // `core` never writes to the process's stdout — that's the CLI's job.
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});

    engine.register_fn("write_file", move |path: &str, contents: &str| {
        writes
            .borrow_mut()
            .push((PathBuf::from(path), contents.to_string()));
    });

    engine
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
