use serde_json::{Map, Value};

use super::translate::entries_of;
use crate::rule::FieldRule;

pub(crate) fn explode(
    rules: Vec<(String, Vec<FieldRule>)>,
    input: &Map<String, Value>,
) -> Vec<(String, Vec<FieldRule>)> {
    let (patterns, plain): (Vec<_>, Vec<_>) =
        rules.into_iter().partition(|(name, _)| name.contains('*'));
    let mut exploded = Vec::new();

    for (name, rules) in plain {
        merge(&mut exploded, name, rules);
    }

    for (pattern, rules) in patterns {
        if entries_of(&pattern).is_some() {
            merge(&mut exploded, pattern, rules);
            continue;
        }

        for (attribute, keys) in attributes(&pattern, input) {
            let rules = rules.iter().map(|rule| with_keys(rule, &keys)).collect();

            merge(&mut exploded, attribute, rules);
        }
    }

    exploded
}

fn merge(rules: &mut Vec<(String, Vec<FieldRule>)>, name: String, additional: Vec<FieldRule>) {
    match rules.iter_mut().find(|(existing, _)| *existing == name) {
        Some((_, existing)) => existing.extend(additional),
        None => rules.push((name, additional)),
    }
}

fn attributes(pattern: &str, input: &Map<String, Value>) -> Vec<(String, Vec<String>)> {
    let segments: Vec<&str> = pattern.split('.').collect();
    let fills_leaves = !pattern.ends_with('*');
    let root = Value::Object(input.clone());
    let mut found = Vec::new();

    walk(
        Some(&root),
        &segments,
        fills_leaves,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut found,
    );

    found
}

fn walk(
    node: Option<&Value>,
    segments: &[&str],
    fills_leaves: bool,
    path: &mut Vec<String>,
    keys: &mut Vec<String>,
    found: &mut Vec<(String, Vec<String>)>,
) {
    let Some((segment, rest)) = segments.split_first() else {
        if fills_leaves || node.is_some() {
            found.push((path.join("."), keys.clone()));
        }

        return;
    };

    if *segment != "*" {
        let child = node.and_then(|node| child_of(node, segment));

        if child.is_none() && !fills_leaves {
            return;
        }

        path.push((*segment).to_owned());
        walk(child, rest, fills_leaves, path, keys, found);
        path.pop();

        return;
    }

    for (key, child) in entries(node) {
        path.push(key.clone());
        keys.push(key);
        walk(Some(child), rest, fills_leaves, path, keys, found);
        keys.pop();
        path.pop();
    }
}

fn child_of<'a>(node: &'a Value, segment: &str) -> Option<&'a Value> {
    match node {
        Value::Object(entries) => entries.get(segment),
        Value::Array(items) => segment
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get(index)),
        _ => None,
    }
}

fn entries(node: Option<&Value>) -> Vec<(String, &Value)> {
    match node {
        Some(Value::Object(entries)) => entries
            .iter()
            .map(|(key, value)| (key.clone(), value))
            .collect(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
        _ => Vec::new(),
    }
}

fn with_keys(rule: &FieldRule, keys: &[String]) -> FieldRule {
    let Some(text) = rule.as_named() else {
        return rule.clone();
    };

    let is_exclusion = rule.name() == "exclude" || rule.name().starts_with("exclude_");

    if !is_exclusion || !text.contains('*') {
        return rule.clone();
    }

    let parameters: Vec<String> = rule
        .parameters()
        .iter()
        .map(|parameter| replace_asterisks(parameter, keys))
        .collect();

    FieldRule::with_parameters(rule.name(), &parameters)
}

fn replace_asterisks(parameter: &str, keys: &[String]) -> String {
    let mut keys = keys.iter();
    let mut replaced = String::new();

    for character in parameter.chars() {
        match (character, keys.clone().next()) {
            ('*', Some(key)) => {
                replaced.push_str(key);
                keys.next();
            }
            _ => replaced.push(character),
        }
    }

    replaced
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::explode;
    use crate::rule::FieldRule;

    fn names(rules: &[(&str, &[&str])], input: Value) -> Vec<(String, Vec<String>)> {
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

        explode(rules, &input)
            .into_iter()
            .map(|(name, rules)| {
                (
                    name,
                    rules
                        .iter()
                        .filter_map(FieldRule::as_named)
                        .map(str::to_owned)
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn it_expands_wildcards_after_the_other_rules_like_laravel() {
        let expanded = names(
            &[
                (
                    "rows.*.name",
                    &["exclude_unless:rows.*.kind,full", "required"],
                ),
                ("tags.*", &["string"]),
                ("title", &["required"]),
                ("rows", &["array"]),
            ],
            json!({ "rows": [{ "kind": "full" }, "not a row", { "name": "x" }] }),
        );

        assert_eq!(
            expanded,
            [
                ("title".to_owned(), vec!["required".to_owned()]),
                ("rows".to_owned(), vec!["array".to_owned()]),
                (
                    "rows.0.name".to_owned(),
                    vec![
                        "exclude_unless:rows.0.kind,full".to_owned(),
                        "required".to_owned()
                    ]
                ),
                (
                    "rows.1.name".to_owned(),
                    vec![
                        "exclude_unless:rows.1.kind,full".to_owned(),
                        "required".to_owned()
                    ]
                ),
                (
                    "rows.2.name".to_owned(),
                    vec![
                        "exclude_unless:rows.2.kind,full".to_owned(),
                        "required".to_owned()
                    ]
                ),
                ("tags.*".to_owned(), vec!["string".to_owned()]),
            ]
        );
    }

    #[test]
    fn it_expands_a_trailing_wildcard_only_over_present_entries() {
        let expanded = names(
            &[
                ("rows.*.files.*", &["file"]),
                ("rows.*.lots.*.kind", &["required"]),
            ],
            json!({ "rows": { "0": { "files": ["a", "b"], "lots": [] }, "1": { "files": [] } } }),
        );

        let names: Vec<&str> = expanded.iter().map(|(name, _)| name.as_str()).collect();

        assert_eq!(names, ["rows.0.files.0", "rows.0.files.1"]);
    }
}
