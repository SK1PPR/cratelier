//! Asking for variables the user did not supply.
//!
//! Without this, the first run of an unfamiliar profile is error, retry,
//! error — the user learns what a profile needs one rejection at a time.
//!
//! Prompting only happens when there is a person to answer: a terminal on
//! stdin. Anywhere else — a pipe, CI, a script — the old behaviour stands
//! and the command fails listing everything it needed at once.

use std::io::{IsTerminal, Write};

use cratelier_core::{
    engine::Vars,
    project::{FieldType, VariableSpec, validate},
};

use crate::error::Result;

/// Whether there is someone to answer a prompt.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// Ask for each declared variable the user has not already supplied.
///
/// Values are validated at the prompt rather than afterwards: someone who
/// mistypes a project name should learn immediately, not after answering
/// four more questions.
///
/// A variable with a default may be answered with an empty line, which
/// takes the default. One that is required with no default is asked again
/// until it gets something valid — there is nothing else to fall back on.
pub fn fill_missing<'a>(
    specs: impl IntoIterator<Item = (&'a String, &'a VariableSpec)>,
    values: &mut Vars,
) -> Result {
    let mut missing: Vec<(&String, &VariableSpec)> = specs
        .into_iter()
        .filter(|(name, _)| !values.contains_key(name.as_str()))
        .collect();

    if missing.is_empty() {
        return Ok(());
    }

    // Ask for what must be answered before what can be skipped. Variables
    // arrive in alphabetical order, which would put `project_name` — the
    // one the user is actually here to give — after two questions they
    // could have pressed enter through.
    missing.sort_by_key(|(_, spec)| !spec.must_be_supplied());

    println!("This profile needs a few values. Press enter to take a default.");
    println!();

    for (name, spec) in missing {
        if let Some(answer) = ask(name, spec)? {
            values.insert(name.clone(), answer);
        }
    }

    println!();
    Ok(())
}

/// Ask for one variable, repeating until the answer is valid.
///
/// `Ok(None)` means the user accepted a default, or declined an optional
/// variable that has none.
fn ask(name: &str, spec: &VariableSpec) -> Result<Option<String>> {
    if let Some(description) = &spec.description {
        println!("  {description}");
    }
    if let Some(hint) = hint(&spec.kind) {
        println!("  {hint}");
    }

    loop {
        let label = match (&spec.default, spec.required) {
            (Some(default), _) => format!("{name} [{default}]: "),
            (None, true) => format!("{name}: "),
            (None, false) => format!("{name} (optional): "),
        };

        print!("  {label}");
        let _ = std::io::stdout().flush();

        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err() || answer.is_empty() {
            // EOF mid-prompt: stop asking and let validation report what is
            // still missing, rather than looping forever on a closed stdin.
            println!();
            return Ok(None);
        }

        let answer = answer.trim().to_string();

        if answer.is_empty() {
            // Defaults are applied later, by the same code that applies
            // them when nobody was asked at all.
            if spec.default.is_some() || !spec.required {
                println!();
                return Ok(None);
            }

            println!("  {name} is required.");
            continue;
        }

        match validate(name, &spec.kind, &answer) {
            Ok(()) => {
                println!();
                return Ok(Some(answer));
            }
            Err(error) => println!("  {}", error.error_message),
        }
    }
}

/// What a valid answer looks like, for types where the name alone does not
/// say.
fn hint(kind: &FieldType) -> Option<String> {
    match kind {
        FieldType::KebabCase => Some("lowercase, hyphenated — e.g. my-thing".to_string()),
        FieldType::SnakeCase => Some("lowercase, underscored — e.g. my_thing".to_string()),
        FieldType::ScreamingSnakeCase => Some("uppercase — e.g. MY_THING".to_string()),
        FieldType::PascalCase => Some("e.g. MyThing".to_string()),
        FieldType::Semver => Some("a version — e.g. 1.85.0".to_string()),
        FieldType::Choice { one_of } => Some(format!("one of: {}", one_of.join(", "))),
        FieldType::Path | FieldType::Text { .. } => None,
    }
}
