use std::collections::HashMap;

use serde_json::{Map, Value};

use super::translate::entries_of;
use crate::rule::FieldRule;

pub(crate) const MAX_EXPANDED_ATTRIBUTES: usize = 20_000;

pub(crate) struct TooManyAttributes {
    pub(crate) field: String,
}

pub(crate) fn explode(
    rules: Vec<(String, Vec<FieldRule>)>,
    input: &Map<String, Value>,
) -> Result<Vec<(String, Vec<FieldRule>)>, TooManyAttributes> {
    let (patterns, plain): (Vec<_>, Vec<_>) =
        rules.into_iter().partition(|(name, _)| name.contains('*'));
    let mut exploded = Exploded::default();

    for (name, rules) in plain {
        exploded.merge(name, rules);
    }

    for (pattern, rules) in patterns {
        if entries_of(&pattern).is_some() {
            exploded.merge(pattern, rules);
            continue;
        }

        let mut found = Vec::new();
        let mut walker = Walker {
            fills_leaves: !pattern.ends_with('*'),
            limit: MAX_EXPANDED_ATTRIBUTES.saturating_sub(exploded.rules.len()),
            path: Vec::new(),
            keys: Vec::new(),
            found: &mut found,
        };
        let segments: Vec<&str> = pattern.split('.').collect();

        if !walker.walk(Some(Node::Root(input)), &segments) {
            return Err(TooManyAttributes {
                field: wildcard_parent(&pattern).to_owned(),
            });
        }

        for (attribute, keys) in found {
            let rules = rules.iter().map(|rule| with_keys(rule, &keys)).collect();

            exploded.merge(attribute, rules);
        }

        if exploded.rules.len() > MAX_EXPANDED_ATTRIBUTES {
            return Err(TooManyAttributes {
                field: wildcard_parent(&pattern).to_owned(),
            });
        }
    }

    Ok(exploded.rules)
}

#[derive(Default)]
struct Exploded {
    rules: Vec<(String, Vec<FieldRule>)>,
    positions: HashMap<String, usize>,
}

impl Exploded {
    fn merge(&mut self, name: String, additional: Vec<FieldRule>) {
        if let Some(&position) = self.positions.get(&name) {
            self.rules[position].1.extend(additional);
            return;
        }

        self.positions.insert(name.clone(), self.rules.len());
        self.rules.push((name, additional));
    }
}

fn wildcard_parent(pattern: &str) -> &str {
    match pattern.split_once(".*") {
        Some((parent, _)) if !parent.is_empty() => parent,
        _ => pattern,
    }
}

#[derive(Clone, Copy)]
enum Node<'a> {
    Root(&'a Map<String, Value>),
    Value(&'a Value),
}

impl<'a> Node<'a> {
    fn child(self, segment: &str) -> Option<Node<'a>> {
        match self {
            Node::Root(entries) | Node::Value(Value::Object(entries)) => {
                entries.get(segment).map(Node::Value)
            }
            Node::Value(Value::Array(items)) => segment
                .parse::<usize>()
                .ok()
                .and_then(|index| items.get(index))
                .map(Node::Value),
            Node::Value(_) => None,
        }
    }

    fn entries(self) -> Vec<(String, Node<'a>)> {
        match self {
            Node::Root(entries) | Node::Value(Value::Object(entries)) => entries
                .iter()
                .map(|(key, value)| (key.clone(), Node::Value(value)))
                .collect(),
            Node::Value(Value::Array(items)) => items
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), Node::Value(value)))
                .collect(),
            Node::Value(_) => Vec::new(),
        }
    }
}

struct Walker<'f> {
    fills_leaves: bool,
    limit: usize,
    path: Vec<String>,
    keys: Vec<String>,
    found: &'f mut Vec<(String, Vec<String>)>,
}

impl Walker<'_> {
    fn walk(&mut self, node: Option<Node<'_>>, segments: &[&str]) -> bool {
        let Some((segment, rest)) = segments.split_first() else {
            if self.fills_leaves || node.is_some() {
                if self.found.len() >= self.limit {
                    return false;
                }

                self.found.push((self.path.join("."), self.keys.clone()));
            }

            return true;
        };

        if *segment != "*" {
            let child = node.and_then(|node| node.child(segment));

            if child.is_none() && !self.fills_leaves {
                return true;
            }

            self.path.push((*segment).to_owned());
            let within = self.walk(child, rest);
            self.path.pop();

            return within;
        }

        for (key, child) in node.map(Node::entries).unwrap_or_default() {
            self.path.push(key.clone());
            self.keys.push(key);
            let within = self.walk(Some(child), rest);
            self.keys.pop();
            self.path.pop();

            if !within {
                return false;
            }
        }

        true
    }
}

fn with_keys(rule: &FieldRule, keys: &[String]) -> FieldRule {
    let Some(text) = rule.as_named() else {
        return rule.clone();
    };

    let is_dependent = rule.name() == "exclude"
        || rule.name().starts_with("exclude_")
        || matches!(rule.name(), "required_if" | "required_unless");

    if !is_dependent || !text.contains('*') {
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
            .unwrap_or_else(|_| unreachable!())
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
