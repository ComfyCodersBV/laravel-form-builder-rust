use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::data;
use crate::php::loosely_equal;
use crate::rule::FieldRule;

pub(crate) struct Exclusion {
    pub(crate) kept: Vec<(String, Vec<FieldRule>)>,
    pub(crate) excluded: Vec<String>,
}

pub(crate) fn exclude(
    rules: Vec<(String, Vec<FieldRule>)>,
    input: &Map<String, Value>,
) -> std::result::Result<Exclusion, String> {
    let boolean_fields: HashSet<String> = rules
        .iter()
        .filter(|(_, field_rules)| field_rules.iter().any(|rule| rule.name() == "boolean"))
        .map(|(name, _)| name.clone())
        .collect();
    let mut excluded: Vec<String> = Vec::new();
    let mut excluded_names: HashSet<String> = HashSet::new();
    let mut kept = Vec::new();

    for (name, field_rules) in rules {
        let mut excludes = is_inside(&name, &excluded_names);

        for rule in field_rules.iter().filter(|rule| is_exclusion(rule)) {
            if excludes {
                break;
            }

            excludes = rule_excludes(rule, input, &boolean_fields).map_err(|problem| {
                format!(
                    "the rule \"{}\" on field \"{name}\" {problem}",
                    rule.as_named().unwrap_or_default()
                )
            })?;
        }

        if excludes {
            excluded_names.insert(name.clone());
            excluded.push(name);
            continue;
        }

        let field_rules = field_rules
            .into_iter()
            .filter(|rule| !is_exclusion(rule))
            .collect();

        kept.push((name, field_rules));
    }

    Ok(Exclusion { kept, excluded })
}

fn is_exclusion(rule: &FieldRule) -> bool {
    let name = rule.name();

    name == "exclude" || name.starts_with("exclude_")
}

fn is_inside(name: &str, excluded: &HashSet<String>) -> bool {
    excluded.contains(name)
        || name
            .match_indices('.')
            .any(|(end, _)| excluded.contains(&name[..end]))
}

fn rule_excludes(
    rule: &FieldRule,
    input: &Map<String, Value>,
    boolean_fields: &HashSet<String>,
) -> std::result::Result<bool, String> {
    let parameters = rule.parameters();

    match (rule.name(), parameters.as_slice()) {
        ("exclude", _) => Ok(true),
        ("exclude_if", [other, values @ ..]) if !values.is_empty() => {
            Ok(data::get(input, other).is_some() && holds(input, other, values, boolean_fields))
        }
        ("exclude_unless", [other, values @ ..]) if !values.is_empty() => {
            Ok(!holds(input, other, values, boolean_fields))
        }
        ("exclude_with", [other, ..]) => Ok(data::get(input, other).is_some()),
        ("exclude_without", others) if !others.is_empty() => Ok(others
            .iter()
            .any(|other| !is_filled(data::get(input, other)))),
        ("exclude_if" | "exclude_unless" | "exclude_with" | "exclude_without", _) => {
            Err("is missing parameters".to_owned())
        }
        _ => Err("has no Laravel Rust counterpart yet".to_owned()),
    }
}

fn holds(
    input: &Map<String, Value>,
    other: &str,
    values: &[String],
    boolean_fields: &HashSet<String>,
) -> bool {
    let current = data::get(input, other).cloned().unwrap_or(Value::Null);
    let as_booleans = current.is_boolean() || boolean_fields.contains(other);
    let strict = current.is_boolean() || current.is_null();

    values
        .iter()
        .map(|value| candidate(value, as_booleans, current.is_null()))
        .any(|candidate| {
            if strict {
                return candidate == current;
            }

            loosely_equal(&current, &candidate)
        })
}

fn candidate(value: &str, as_booleans: bool, as_null: bool) -> Value {
    match value {
        "true" if as_booleans => Value::Bool(true),
        "false" if as_booleans => Value::Bool(false),
        _ if as_null && value.eq_ignore_ascii_case("null") => Value::Null,
        _ => Value::String(value.to_owned()),
    }
}

fn is_filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(object)) => !object.is_empty(),
        Some(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::exclude;
    use crate::rule::FieldRule;

    fn kept(rules: &[(&str, &[&str])], input: Value) -> Vec<String> {
        let Value::Object(input) = input else {
            unreachable!();
        };
        let rules = rules
            .iter()
            .map(|(name, rules)| {
                (
                    (*name).to_owned(),
                    rules.iter().copied().map(FieldRule::from).collect(),
                )
            })
            .collect();

        exclude(rules, &input)
            .unwrap()
            .kept
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn it_excludes_like_laravel_against_the_posted_values() {
        let rules: &[(&str, &[&str])] = &[
            ("action", &[]),
            ("destination", &["exclude_unless:action,rebook", "required"]),
            ("note", &["exclude_if:action,return"]),
            ("always", &["exclude"]),
            ("after", &["exclude_unless:always,1"]),
            ("always.nested", &[]),
        ];

        let names = kept(
            rules,
            json!({ "action": "return", "destination": "Lyon", "note": "x", "always": 1 }),
        );

        assert_eq!(names, ["action", "after"]);
    }

    #[test]
    fn it_matches_booleans_strictly_and_numbers_loosely() {
        let rules: &[(&str, &[&str])] = &[("extra_number", &["exclude_unless:extra,true,1"])];

        for (sent, validated) in [
            (json!(true), true),
            (json!("1"), true),
            (json!(1), true),
            (json!("1.0"), true),
            (json!(false), false),
            (json!("0"), false),
            (json!(null), false),
        ] {
            let names = kept(rules, json!({ "extra": sent, "extra_number": "x" }));

            assert_eq!(names.len() == 1, validated, "extra = {sent}");
        }

        let names = kept(rules, Value::Object(Map::new()));

        assert!(names.is_empty());
    }

    #[test]
    fn it_reads_true_and_false_as_booleans_for_a_boolean_field() {
        let rules: &[(&str, &[&str])] = &[
            ("flag", &["nullable", "boolean"]),
            ("detail", &["exclude_unless:flag,false"]),
        ];

        let with_zero = kept(rules, json!({ "flag": "0", "detail": "x" }));
        let with_one = kept(rules, json!({ "flag": "1", "detail": "x" }));

        assert_eq!(with_zero, ["flag", "detail"]);
        assert_eq!(with_one, ["flag"]);
    }
}
