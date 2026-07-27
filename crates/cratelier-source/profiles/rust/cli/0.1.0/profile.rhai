// rust/cli 0.1.0 — a single-binary command-line tool.
//
// Everything shared with the other Rust profiles comes from rust/base; this
// script only adds the entry point and tells base what kind of crate to
// describe.

fn generate(vars) {
    let name = vars.project_name;

    vars.profile_ref = "rust/cli@0.1.0";
    vars.summary = "A command-line tool.";
    vars.crate_kind = "bin";
    call_parent(vars);

    write_main(name);
}

/// The binary's entry point: argument handling, and tests for it.
fn write_main(name) {
    write_file(`crates/${name}/src/main.rs`, `//! ${name} — command-line entry point.
//!
//! Argument handling lives in [` + "`run`" + `] rather than in [` + "`main`" + `] so it can be
//! tested without spawning a process.

use std::process::ExitCode;

/// What to print when asked for help.
const HELP: &str = "\
${name} — a command-line tool.

USAGE:
    ${name} [OPTIONS]

OPTIONS:
    -h, --help       Print this help text
    -V, --version    Print the version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match run(&args) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("${name}: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Handle one invocation's arguments, returning what to print on success.
fn run(args: &[String]) -> Result<String, String> {
    match args.first().map(String::as_str) {
        None | Some("-h") | Some("--help") => Ok(HELP.to_string()),
        Some("-V") | Some("--version") => Ok(format!(
            "{} {}\n",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION")
        )),
        Some(other) => Err(format!("unrecognized argument '{other}' (try --help)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn no_arguments_prints_help() {
        assert_eq!(run(&args(&[])).unwrap(), HELP);
    }

    #[test]
    fn version_flag_reports_the_package_version() {
        let output = run(&args(&["--version"])).unwrap();
        assert!(output.starts_with(env!("CARGO_PKG_NAME")));
    }

    #[test]
    fn an_unknown_argument_is_an_error_naming_it() {
        let error = run(&args(&["--nope"])).unwrap_err();
        assert!(error.contains("--nope"));
    }
}
`);
}
