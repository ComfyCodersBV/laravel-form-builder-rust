use serde_json::{Map, Value, json};

use super::date::is_set;
use super::{Field, Variant, kind};
use crate::php::{array_key, is_array, php_string, truthy};

const OPTION_KEYS: [&str; 6] = [
    "help",
    "description",
    "disabled",
    "href",
    "linkLabel",
    "target",
];

const SAFE_SCHEMES: [&str; 4] = ["http", "https", "mailto", "tel"];

const PHP_TRIMMED: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

impl Field<kind::Radio> {
    pub const NEW_TAB: &'static str = "_blank";

    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("radio", name);
        field.state.variant = Variant::Radio;
        field
    }

    pub fn description(self, description: impl Into<String>) -> Self {
        self.attribute("description", description.into())
    }

    pub fn tiles(self, tiles: bool) -> Self {
        self.attribute("tiles", tiles)
    }

    pub fn link(self, href: impl Into<String>, label: impl Into<String>) -> Self {
        self.attribute("href", href.into())
            .attribute("linkLabel", label.into())
    }

    pub fn link_target(self, target: impl Into<String>) -> Self {
        self.attribute("linkTarget", target.into())
    }

    pub fn open_links_in_new_tab(self, new_tab: bool) -> Self {
        self.attribute("linksInNewTab", new_tab)
    }

    pub fn is_safe_href(href: &str) -> bool {
        let href = href.trim_matches(PHP_TRIMMED);

        if href.is_empty() {
            return false;
        }

        let Some(scheme) = scheme_of(href) else {
            return true;
        };

        SAFE_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str())
    }
}

pub(crate) fn radio_schema(schema: &mut Map<String, Value>) {
    let new_tab = schema
        .shift_remove("linksInNewTab")
        .is_some_and(|value| truthy(&value));

    if is_set(schema, "href") && !is_safe(schema.get("href")) {
        for key in ["href", "linkLabel", "linkTarget"] {
            schema.shift_remove(key);
        }
    }

    if new_tab && is_set(schema, "href") && !is_set(schema, "linkTarget") {
        schema.insert(
            "linkTarget".to_owned(),
            Field::<kind::Radio>::NEW_TAB.into(),
        );
    }

    let has_rows = match schema.get("options") {
        Some(Value::Array(options)) => options.iter().any(is_array),
        Some(Value::Object(options)) => options.values().any(is_array),
        _ => false,
    };

    if has_rows && let Some(options) = schema.get("options") {
        let normalized = Value::Array(normalize_options(options));

        schema.insert("options".to_owned(), normalized);
    }

    if !new_tab {
        return;
    }

    match schema.get_mut("options") {
        Some(Value::Array(options)) => options.iter_mut().for_each(open_in_new_tab),
        Some(Value::Object(options)) => options.values_mut().for_each(open_in_new_tab),
        _ => {}
    }
}

pub(crate) fn group_radios(schemas: Vec<Map<String, Value>>) -> Vec<Value> {
    let mut groups: Vec<(String, usize, Map<String, Value>)> = Vec::new();
    let mut skipped = vec![false; schemas.len()];

    for (index, schema) in schemas.iter().enumerate() {
        let field_type = schema.get("type").and_then(Value::as_str);
        let Some(name) = schema.get("name").filter(|name| truthy(name)) else {
            continue;
        };
        let key = php_string(name);
        let position = groups.iter().position(|(existing, _, _)| *existing == key);

        match field_type {
            Some("radio") if schema.contains_key("value") => {
                let group = match position {
                    Some(position) => &mut groups[position].2,
                    None => {
                        groups.push((key, index, new_group(name, Value::Null, schema, Vec::new())));
                        let last = groups.len() - 1;
                        &mut groups[last].2
                    }
                };

                merge_inline(group, schema);
                with_tiles(group, schema);

                if let Some(Value::Array(options)) = group.get_mut("options") {
                    options.push(Value::Object(safe_link(radio_option(schema))));
                }
            }
            Some("radios") => {
                let options = normalize_options(schema.get("options").unwrap_or(&Value::Null));

                match position {
                    None => {
                        let label = schema.get("label").cloned().unwrap_or(Value::Null);
                        let mut group = new_group(name, label, schema, options);

                        with_tiles(&mut group, schema);
                        groups.push((key, index, group));
                    }
                    Some(position) => {
                        let group = &mut groups[position].2;

                        if group.get("label").is_none_or(Value::is_null) {
                            let label = schema.get("label").cloned().unwrap_or(Value::Null);
                            group.insert("label".to_owned(), label);
                        }

                        merge_inline(group, schema);

                        if let Some(Value::Array(existing)) = group.get_mut("options") {
                            existing.extend(options);
                        }

                        with_tiles(group, schema);
                    }
                }
            }
            _ => continue,
        }

        skipped[index] = true;
    }

    let mut output = Vec::new();

    for (index, schema) in schemas.into_iter().enumerate() {
        if let Some(position) = groups.iter().position(|(_, first, _)| *first == index) {
            output.push(Value::Object(std::mem::take(&mut groups[position].2)));
        }

        if !skipped[index] {
            output.push(Value::Object(schema));
        }
    }

    output
}

fn new_group(
    name: &Value,
    label: Value,
    schema: &Map<String, Value>,
    options: Vec<Value>,
) -> Map<String, Value> {
    let mut group = Map::new();

    group.insert("type".to_owned(), "radios".into());
    group.insert("name".to_owned(), name.clone());
    group.insert("label".to_owned(), label);
    group.insert(
        "inline".to_owned(),
        Value::Bool(schema.get("inline").is_some_and(truthy)),
    );
    group.insert("options".to_owned(), Value::Array(options));

    group
}

fn merge_inline(group: &mut Map<String, Value>, schema: &Map<String, Value>) {
    let inline =
        group.get("inline").is_some_and(truthy) || schema.get("inline").is_some_and(truthy);

    group.insert("inline".to_owned(), Value::Bool(inline));
}

fn with_tiles(group: &mut Map<String, Value>, schema: &Map<String, Value>) {
    if schema.get("tiles") == Some(&Value::Bool(true)) {
        group.insert("tiles".to_owned(), Value::Bool(true));
    }
}

fn radio_option(schema: &Map<String, Value>) -> Map<String, Value> {
    let value = schema.get("value").cloned().unwrap_or(Value::Null);
    let label = schema
        .get("label")
        .filter(|label| !label.is_null())
        .cloned()
        .unwrap_or_else(|| Value::String(php_string(&value)));
    let copied = |key: &str| schema.get(key).cloned().unwrap_or(Value::Null);
    let mut option = Map::new();

    for (key, value) in [
        ("value", value),
        ("label", label),
        ("help", copied("help")),
        ("description", copied("description")),
        ("disabled", Value::Bool(is_set(schema, "disabled"))),
        ("href", copied("href")),
        ("linkLabel", copied("linkLabel")),
        ("target", copied("linkTarget")),
    ] {
        if !value.is_null() && value != Value::Bool(false) {
            option.insert(key.to_owned(), value);
        }
    }

    option
}

fn normalize_options(options: &Value) -> Vec<Value> {
    match options {
        Value::Object(options) => options
            .iter()
            .map(|(key, label)| match label {
                Value::Object(details) => {
                    let mut option = Map::new();

                    option.insert("value".to_owned(), array_key(key));

                    for (detail, value) in details {
                        option.insert(detail.clone(), value.clone());
                    }

                    normalize_option(&option)
                }
                Value::Array(_) => {
                    let mut option = Map::new();

                    option.insert("value".to_owned(), array_key(key));

                    normalize_option(&option)
                }
                label => json!({ "value": array_key(key), "label": php_string(label) }),
            })
            .collect(),
        Value::Array(options) => options
            .iter()
            .filter_map(|option| match option {
                Value::Object(option) if option.contains_key("value") => {
                    Some(normalize_option(option))
                }
                Value::String(_) | Value::Number(_) => {
                    Some(json!({ "value": option, "label": php_string(option) }))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn normalize_option(option: &Map<String, Value>) -> Value {
    let value = option.get("value").cloned().unwrap_or(Value::Null);
    let label = php_string(
        option
            .get("label")
            .filter(|label| !label.is_null())
            .unwrap_or(&value),
    );
    let mut normalized = Map::new();

    normalized.insert("value".to_owned(), value);
    normalized.insert("label".to_owned(), Value::String(label));

    for key in OPTION_KEYS {
        if let Some(detail) = option.get(key).filter(|detail| !detail.is_null()) {
            normalized.insert(key.to_owned(), detail.clone());
        }
    }

    Value::Object(safe_link(normalized))
}

fn safe_link(mut option: Map<String, Value>) -> Map<String, Value> {
    if !option.contains_key("href") || is_safe(option.get("href")) {
        return option;
    }

    for key in ["href", "linkLabel", "target"] {
        option.shift_remove(key);
    }

    option
}

fn open_in_new_tab(option: &mut Value) {
    let Value::Object(option) = option else {
        return;
    };

    if is_set(option, "href") && !is_set(option, "target") {
        option.insert("target".to_owned(), Field::<kind::Radio>::NEW_TAB.into());
    }
}

fn is_safe(href: Option<&Value>) -> bool {
    href.and_then(Value::as_str)
        .is_some_and(Field::<kind::Radio>::is_safe_href)
}

fn scheme_of(href: &str) -> Option<&str> {
    let (scheme, _) = href.split_once(':')?;
    let mut characters = scheme.chars();
    let starts_with_letter = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    let rest_is_scheme =
        characters.all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character));

    (starts_with_letter && rest_is_scheme).then_some(scheme)
}
