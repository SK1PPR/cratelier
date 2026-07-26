//! One module per subcommand: parse its arguments, call into core/source,
//! print the result.

pub mod diff_template;
pub mod doctor;
pub mod new;
pub mod profile_list;
pub mod profile_validate;
pub mod search;
pub mod verify;

use std::collections::BTreeMap;

use cratelier_core::{engine::Vars, verify::validate_values};
use cratelier_source::{Resolved, embedded};

use crate::error::{CliError, Result};

/// Turn `--var name=value` arguments into the variable map a hook receives.
pub fn parse_vars(raw: &[String]) -> Result<Vars> {
    let mut vars = BTreeMap::new();

    for entry in raw {
        let (name, value) = entry
            .split_once('=')
            .ok_or_else(|| CliError::MalformedVar(entry.clone()))?;

        if name.is_empty() {
            return Err(CliError::MalformedVar(entry.clone()));
        }

        vars.insert(name.to_string(), value.to_string());
    }

    Ok(vars)
}

/// Check values against everything the chain declares, failing with every
/// problem at once rather than the first.
pub fn check_vars(chain: &[Resolved], vars: &Vars) -> Result {
    let specs = embedded::merged_variables(chain);
    let errors = validate_values(specs.iter().map(|(name, spec)| (name, *spec)), vars);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(CliError::Variables(errors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vars_parse_into_names_and_values() {
        let vars = parse_vars(&["project_name=my-tool".into(), "msrv=1.85.0".into()]).unwrap();

        assert_eq!(vars["project_name"], "my-tool");
        assert_eq!(vars["msrv"], "1.85.0");
    }

    #[test]
    fn a_value_may_contain_further_equals_signs() {
        let vars = parse_vars(&["flags=a=b".into()]).unwrap();

        assert_eq!(vars["flags"], "a=b");
    }

    #[test]
    fn an_empty_value_is_allowed_but_an_empty_name_is_not() {
        assert_eq!(parse_vars(&["empty=".into()]).unwrap()["empty"], "");
        assert!(parse_vars(&["=value".into()]).is_err());
    }

    #[test]
    fn a_var_without_an_equals_sign_is_rejected_by_name() {
        let error = parse_vars(&["project_name".into()]).unwrap_err();

        assert!(error.to_string().contains("project_name"));
    }

    #[test]
    fn a_chain_rejects_values_it_does_not_declare() {
        let chain = embedded::resolve_chain("rust/cli@0.1.0").unwrap();
        let vars = parse_vars(&["project_name=my-tool".into(), "nope=1".into()]).unwrap();

        let error = check_vars(&chain, &vars).unwrap_err();

        assert!(error.to_string().contains("nope"));
    }

    #[test]
    fn a_chain_accepts_the_variables_its_parent_declares() {
        let chain = embedded::resolve_chain("rust/cli@0.1.0").unwrap();
        let vars = parse_vars(&["project_name=my-tool".into(), "edition=2021".into()]).unwrap();

        assert!(check_vars(&chain, &vars).is_ok());
    }
}
