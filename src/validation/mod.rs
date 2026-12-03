mod dates;
mod exclusion;
mod money;
mod options;
mod translate;
mod types;

use laravel::validation::{InvalidInput, ValidationError};
use serde_json::{Map, Value};

use crate::data;
use crate::php::keys_form_a_list;
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::{Error, Result};

pub(crate) async fn validated_values(
    rules: Vec<(String, Vec<FieldRule>)>,
    attributes: &[(String, String)],
    mut input: Map<String, Value>,
    settings: &FormSettings,
) -> std::result::Result<Map<String, Value>, ValidationError> {
    let exclusion =
        exclusion::exclude(rules, &input).map_err(|problem| failure(Error::Definition(problem)))?;
    let validator =
        translate::validator(&exclusion.kept, attributes, &input, settings).map_err(failure)?;

    if let Err(error) = validator.validate(&input).await {
        return Err(match error {
            ValidationError::Invalid(errors) => {
                ValidationError::Invalid(entries_last(errors, &exclusion.kept))
            }
            other => other,
        });
    }

    for name in &exclusion.excluded {
        data::forget(&mut input, name);
    }

    let lists: Vec<&str> = exclusion
        .kept
        .iter()
        .filter_map(|(name, _)| translate::entries_of(name))
        .collect();
    let has_entries = |name: &str, rules: &[FieldRule]| {
        lists.contains(&name)
            && is_array_rule(rules)
            && data::get(&input, name).is_some_and(|value| match value {
                Value::Array(items) => !items.is_empty(),
                Value::Object(items) => !items.is_empty(),
                _ => false,
            })
    };
    let (with_entries, plain): (Vec<_>, Vec<_>) = exclusion
        .kept
        .iter()
        .partition(|(name, rules)| has_entries(name, rules));
    let mut with_entries: Vec<&String> = with_entries.into_iter().map(|(name, _)| name).collect();

    with_entries.sort_by_key(|name| lists.iter().position(|list| list == name));

    let children_of = |name: &str| -> Vec<&str> {
        exclusion
            .kept
            .iter()
            .filter_map(|(other, _)| other.strip_prefix(name))
            .filter(|rest| rest.len() > 1 && rest.starts_with('.'))
            .collect()
    };
    let has_nested_rules = |name: &str, rules: &[FieldRule]| {
        let children = children_of(name);

        !lists.contains(&name)
            && is_array_rule(rules)
            && !children.is_empty()
            && children.iter().all(|child| !child.contains('*'))
            && data::get(&input, name).is_some_and(|value| !value.is_null())
    };
    let (parents, plain): (Vec<_>, Vec<_>) = plain
        .into_iter()
        .partition(|(name, rules)| has_nested_rules(name, rules));
    let plain: Vec<&String> = plain.into_iter().map(|(name, _)| name).collect();
    let mut validated = Map::new();

    for name in plain.into_iter().chain(with_entries) {
        if let Some(value) = data::get(&input, name) {
            data::set(&mut validated, name, value.clone());
        }
    }

    for (parent, _) in parents {
        if let Some(Value::Object(children)) = data::get(&validated, parent)
            && keys_form_a_list(children.keys().map(String::as_str))
        {
            let list = Value::Array(children.values().cloned().collect());

            data::set(&mut validated, parent, list);
        }
    }

    Ok(validated)
}

fn is_array_rule(rules: &[FieldRule]) -> bool {
    rules
        .iter()
        .any(|rule| matches!(rule.as_named(), Some("array" | "list")))
}

fn entries_last(errors: InvalidInput, rules: &[(String, Vec<FieldRule>)]) -> InvalidInput {
    let lists: Vec<String> = rules
        .iter()
        .filter_map(|(name, _)| translate::entries_of(name))
        .map(|list| format!("{list}."))
        .collect();

    if lists.is_empty() {
        return errors;
    }

    let list_of = |field: &str| {
        lists
            .iter()
            .position(|list| field.starts_with(list.as_str()))
    };
    let mut ordered: Vec<(&String, &Vec<String>)> = errors.errors().iter().collect();

    ordered.sort_by_key(|(field, _)| list_of(field).map_or(0, |position| position + 1));

    let mut reordered = InvalidInput::new();

    for (field, messages) in ordered {
        for message in messages {
            reordered.add(field.clone(), message.clone());
        }
    }

    reordered
}

pub(crate) fn failure(error: Error) -> ValidationError {
    ValidationError::Failed(laravel::Error::from(error))
}

pub(crate) fn definition<T>(result: Result<T>) -> std::result::Result<T, ValidationError> {
    result.map_err(failure)
}
