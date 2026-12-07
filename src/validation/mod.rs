mod charset;
mod compiled;
mod conditional;
mod dates;
mod exclusion;
mod expand;
mod files;
mod money;
mod options;
pub(crate) mod pcre;
mod recaptcha;
mod translate;
mod types;
mod url;

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use laravel::validation::{InvalidInput, ValidationError};
use serde_json::{Map, Value};

use crate::data;
use crate::php::keys_form_a_list;
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::upload::Uploads;
use crate::{Error, Result};

pub(crate) async fn validated_values(
    rules: Vec<(String, Vec<FieldRule>)>,
    attributes: &[(String, String)],
    mut input: Map<String, Value>,
    settings: &FormSettings,
    validates: impl Fn(&str) -> bool,
    uploads: &Uploads,
    client_ip: Option<IpAddr>,
) -> std::result::Result<Map<String, Value>, ValidationError> {
    let declared: HashSet<String> = rules.iter().map(|(name, _)| name.clone()).collect();
    let rules = expand::explode(rules, &input)
        .map_err(too_many_attributes)?
        .into_iter()
        .filter(|(name, _)| validates(name))
        .collect();
    let exclusion =
        exclusion::exclude(rules, &input).map_err(|problem| failure(Error::Definition(problem)))?;
    let validator = translate::validator(
        &exclusion.kept,
        &declared,
        attributes,
        &input,
        settings,
        uploads,
        client_ip,
    )
    .map_err(failure)?;

    if let Err(error) = validator.validate(&input).await {
        return Err(match error {
            ValidationError::Invalid(errors) => {
                ValidationError::Invalid(in_rule_order(errors, &exclusion.kept))
            }
            other => other,
        });
    }

    for name in &exclusion.excluded {
        data::forget(&mut input, name);
    }

    let lists: HashSet<&str> = exclusion
        .kept
        .iter()
        .filter_map(|(name, _)| translate::entries_of(name))
        .collect();
    let nested = NestedRules::of(&exclusion.kept);
    let has_entries = |name: &str, rules: &[FieldRule]| {
        lists.contains(name)
            && is_array_rule(rules)
            && data::get(&input, name).is_some_and(|value| match value {
                Value::Array(items) => !items.is_empty(),
                Value::Object(items) => !items.is_empty(),
                _ => false,
            })
    };
    let has_nested_rules = |name: &str, rules: &[FieldRule]| {
        !lists.contains(name)
            && is_array_rule(rules)
            && nested.has_only_plain_children(name)
            && data::get(&input, name).is_some_and(|value| !value.is_null())
    };
    let mut deferred: HashSet<&str> = HashSet::new();
    let mut created: Vec<&str> = Vec::new();
    let mut validated = Map::new();

    for (name, rules) in &exclusion.kept {
        if let Some(list) = translate::entries_of(name) {
            if deferred.contains(list)
                && let Some(value) = data::get(&input, list)
            {
                set_path(&mut validated, list, value.clone());
            }

            continue;
        }

        if has_entries(name, rules) {
            deferred.insert(name);
            continue;
        }

        if has_nested_rules(name, rules) {
            continue;
        }

        if let Some(value) = data::get(&input, name) {
            set_path(&mut validated, name, value.clone());
            created.extend(name.match_indices('.').map(|(end, _)| &name[..end]));
        }
    }

    created.sort_by(|first, second| {
        second
            .split('.')
            .count()
            .cmp(&first.split('.').count())
            .then(first.cmp(second))
    });
    created.dedup();

    for container in created {
        if let Some(Value::Object(children)) = data::get(&validated, container)
            && keys_form_a_list(children.keys().map(String::as_str))
        {
            let list = Value::Array(children.values().cloned().collect());

            set_path(&mut validated, container, list);
        }
    }

    Ok(validated)
}

fn set_path(data: &mut Map<String, Value>, path: &str, value: Value) {
    let Some((first, rest)) = path.split_once('.') else {
        data.insert(path.to_owned(), value);
        return;
    };

    let child = data
        .entry(first.to_owned())
        .or_insert_with(|| Value::Object(Map::new()));

    set_in(child, rest, value);
}

fn set_in(target: &mut Value, path: &str, value: Value) {
    let (first, rest) = path
        .split_once('.')
        .map_or((path, None), |(first, rest)| (first, Some(rest)));

    if let Value::Array(items) = target
        && let Some(item) = first
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get_mut(index))
    {
        match rest {
            Some(rest) => set_in(item, rest, value),
            None => *item = value,
        }

        return;
    }

    if !target.is_object() {
        *target = Value::Object(Map::new());
    }

    if let Value::Object(entries) = target {
        set_path(entries, path, value);
    }
}

fn is_array_rule(rules: &[FieldRule]) -> bool {
    rules
        .iter()
        .any(|rule| matches!(rule.as_named(), Some("array" | "list")))
}

struct NestedRules<'a> {
    parents: HashMap<&'a str, bool>,
}

impl<'a> NestedRules<'a> {
    fn of(rules: &'a [(String, Vec<FieldRule>)]) -> Self {
        let array_names: HashSet<&str> = rules
            .iter()
            .filter(|(_, rules)| is_array_rule(rules))
            .map(|(name, _)| name.as_str())
            .collect();
        let mut parents: HashMap<&'a str, bool> = HashMap::new();

        for (name, _) in rules {
            for (end, _) in name.match_indices('.') {
                let parent = &name[..end];

                if !array_names.contains(parent) || end + 1 == name.len() {
                    continue;
                }

                let plain = parents.entry(parent).or_insert(true);
                *plain = *plain && !name[end + 1..].contains('*');
            }
        }

        Self { parents }
    }

    fn has_only_plain_children(&self, name: &str) -> bool {
        self.parents.get(name).copied().unwrap_or(false)
    }
}

fn too_many_attributes(too_many: expand::TooManyAttributes) -> ValidationError {
    let mut errors = InvalidInput::new();

    errors.add(
        too_many.field.clone(),
        format!(
            "The {} field has more than {} values to validate.",
            too_many.field,
            expand::MAX_EXPANDED_ATTRIBUTES
        ),
    );

    ValidationError::Invalid(errors)
}

fn in_rule_order(errors: InvalidInput, rules: &[(String, Vec<FieldRule>)]) -> InvalidInput {
    let mut ranks: HashMap<&str, usize> = HashMap::new();
    let mut list_ranks: HashMap<&str, usize> = HashMap::new();

    for (position, (name, _)) in rules.iter().enumerate() {
        ranks.entry(name.as_str()).or_insert(position);

        if let Some(list) = translate::entries_of(name) {
            list_ranks.entry(list).or_insert(position);
        }
    }

    let rank = |field: &str| {
        ranks
            .get(field)
            .copied()
            .or_else(|| {
                field
                    .match_indices('.')
                    .filter_map(|(end, _)| list_ranks.get(&field[..end]).copied())
                    .min()
            })
            .unwrap_or(rules.len())
    };
    let mut ordered: Vec<(usize, &String, &Vec<String>)> = errors
        .errors()
        .iter()
        .map(|(field, messages)| (rank(field), field, messages))
        .collect();

    ordered.sort_by_key(|(rank, _, _)| *rank);

    let mut reordered = InvalidInput::new();

    for (_, field, messages) in ordered {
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
