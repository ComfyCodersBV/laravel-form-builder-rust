use serde::Serialize;
use serde_json::{Map, Value, json};

use super::date::is_set;
use super::{Field, FieldState, Variant, kind};
use crate::option::{DependentOption, DisabledOption};
use crate::php::{array_entries, is_scalar, php_string, truthy};
use crate::rule::FieldRule;
use crate::translations::field_translation;

const DEFAULT_VALUE_KEY: &str = "id";
const DEFAULT_LABEL_KEY: &str = "name";

#[derive(Debug, Clone, Default)]
pub(crate) struct SelectOptions {
    groups: Option<Value>,
    depends_on: Option<String>,
    options_per_value: Value,
}

impl Field<kind::Select> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("select", name);
        field.state.variant = Variant::Select(Box::default());
        field
    }

    pub fn separator() -> Value {
        json!({ "separator": true, "disabled": true })
    }

    pub fn option_groups(mut self, groups: impl Serialize) -> Self {
        match self.php_array("option groups", groups) {
            Some(groups) => self.with_select(|select| select.groups = Some(groups)),
            None => self,
        }
    }

    pub fn options_for(
        mut self,
        field: impl Into<String>,
        options_per_value: impl Serialize,
    ) -> Self {
        let field = field.into();

        match self.php_array("options per value", options_per_value) {
            Some(options) => self.with_select(|select| {
                select.depends_on = Some(field);
                select.options_per_value = options;
            }),
            None => self,
        }
    }

    pub fn option_code(mut self, column: impl Into<String>) -> Self {
        let column = column.into();

        if column.is_empty() {
            self.state.attributes.shift_remove("optionCode");
            return self;
        }

        self.attribute("optionCode", column)
    }

    pub fn search_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();

        if url.is_empty() {
            self.state.attributes.shift_remove("searchUrl");
            return self;
        }

        self.attribute("searchUrl", url)
    }

    pub fn min_search_length(self, length: i64) -> Self {
        self.attribute("minSearchLength", length.max(1))
    }

    pub fn selected(self, value: impl Into<Value>, label: impl Into<String>) -> Self {
        self.selected_with_code(value, label, Value::Null)
    }

    pub fn selected_with_code(
        mut self,
        value: impl Into<Value>,
        label: impl Into<String>,
        code: impl Into<Value>,
    ) -> Self {
        let value = value.into();

        if value.is_null() || value == Value::String(String::new()) {
            self.state.attributes.shift_remove("selected");
            return self;
        }

        let label = label.into();
        let label = if label.is_empty() {
            php_string(&value)
        } else {
            label
        };
        let mut selected = Map::new();

        selected.insert("value".to_owned(), value);
        selected.insert("label".to_owned(), Value::String(label));

        let code = code.into();

        if !code.is_null() && code != Value::String(String::new()) {
            selected.insert("code".to_owned(), Value::String(php_string(&code)));
        }

        self.attribute("selected", Value::Object(selected))
    }

    pub fn clearable(self, clearable: bool) -> Self {
        self.attribute("clearable", clearable)
    }

    pub fn unique_in_repeater(mut self, unique: bool) -> Self {
        if unique {
            return self.attribute("uniqueInRepeater", true);
        }

        self.state.attributes.shift_remove("uniqueInRepeater");
        self
    }

    pub fn multiple(self, multiple: bool) -> Self {
        if !multiple {
            return self;
        }

        self.attribute("multiple", true)
    }

    fn with_select(mut self, change: impl FnOnce(&mut SelectOptions)) -> Self {
        if let Variant::Select(select) = &mut self.state.variant {
            change(select);
        }

        self
    }
}

struct OptionKeys<'a> {
    value: &'a str,
    label: &'a str,
}

impl<'a> OptionKeys<'a> {
    fn of(attributes: &'a Map<String, Value>) -> Self {
        Self {
            value: attributes
                .get("optionValue")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_VALUE_KEY),
            label: attributes
                .get("optionLabel")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_LABEL_KEY),
        }
    }

    fn rows(&self, options: &Value) -> Vec<Value> {
        let from_list = options.is_array();

        array_entries(options)
            .into_iter()
            .map(|(key, option)| self.row(&key, option, from_list))
            .collect()
    }

    fn row(&self, key: &str, option: &Value, from_list: bool) -> Value {
        if matches!(option, Value::Array(_) | Value::Object(_)) {
            return self.keyed_row(key, option, from_list);
        }

        let value = if from_list {
            option.clone()
        } else {
            Value::String(key.to_owned())
        };
        let text = |value: &Value| {
            if is_scalar(value) {
                php_string(value)
            } else {
                String::new()
            }
        };
        let mut row = Map::new();

        row.insert(self.value.to_owned(), Value::String(text(&value)));
        row.insert(self.label.to_owned(), Value::String(text(option)));

        Value::Object(row)
    }

    fn keyed_row(&self, key: &str, row: &Value, from_list: bool) -> Value {
        if from_list
            || row.get("separator").is_some_and(truthy)
            || self.row_value(key, row, true).is_some()
        {
            return row.clone();
        }

        let mut keyed = Map::new();

        keyed.insert(self.value.to_owned(), Value::String(key.to_owned()));

        match row {
            Value::Object(entries) => {
                for (entry, value) in entries {
                    keyed.insert(entry.clone(), value.clone());
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    keyed.insert(index.to_string(), item.clone());
                }
            }
            _ => {}
        }

        Value::Object(keyed)
    }

    fn row_value(&self, key: &str, row: &Value, from_list: bool) -> Option<String> {
        let value = [row.get(self.value), row.get("value")]
            .into_iter()
            .flatten()
            .find(|value| !value.is_null())
            .cloned()
            .or_else(|| (!from_list).then(|| Value::String(key.to_owned())))?;

        is_scalar(&value).then(|| php_string(&value))
    }

    fn disabled_value(&self, key: &str, option: &Value, from_list: bool) -> Option<String> {
        let Value::Object(row) = option else {
            return None;
        };

        if !row.get("disabled").is_some_and(truthy) || row.get("separator").is_some_and(truthy) {
            return None;
        }

        self.row_value(key, option, from_list)
    }

    fn allowed_values(&self, options: &Value) -> Vec<String> {
        let from_list = options.is_array();

        array_entries(options)
            .into_iter()
            .filter_map(|(key, option)| {
                let row = self.row(&key, option, from_list);

                if row.get("disabled").is_some_and(truthy)
                    || row.get("separator").is_some_and(truthy)
                {
                    return None;
                }

                self.row_value(&key, &row, from_list)
            })
            .collect()
    }
}

impl SelectOptions {
    pub(crate) fn extra_rules(
        &self,
        name: &str,
        attributes: &Map<String, Value>,
    ) -> Vec<FieldRule> {
        let keys = OptionKeys::of(attributes);
        let mut rules = Vec::new();

        if let Some(depends_on) = self.depends_on.as_deref().filter(|_| !name.is_empty()) {
            rules.push(FieldRule::from(DependentOption::new(
                name,
                depends_on,
                self.allowed_values(&keys),
            )));
        }

        let mut disabled: Vec<String> = Vec::new();

        for value in self.disabled_values(attributes, &keys) {
            if !disabled.contains(&value) {
                disabled.push(value);
            }
        }

        if !disabled.is_empty() {
            rules.push(FieldRule::from(DisabledOption::new(disabled)));
        }

        rules
    }

    fn disabled_values(
        &self,
        attributes: &Map<String, Value>,
        keys: &OptionKeys<'_>,
    ) -> Vec<String> {
        let groups = self
            .groups
            .as_ref()
            .map(array_entries)
            .unwrap_or_default()
            .into_iter()
            .map(|(_, options)| options);

        attributes
            .get("options")
            .into_iter()
            .chain(groups)
            .flat_map(|options| {
                let from_list = options.is_array();

                array_entries(options)
                    .into_iter()
                    .filter_map(move |(key, option)| keys.disabled_value(&key, option, from_list))
            })
            .collect()
    }

    fn allowed_values(&self, keys: &OptionKeys<'_>) -> Vec<(String, Vec<String>)> {
        array_entries(&self.options_per_value)
            .into_iter()
            .map(|(controlling_value, options)| (controlling_value, keys.allowed_values(options)))
            .collect()
    }

    pub(crate) fn problem(&self, name: &str, attributes: &Map<String, Value>) -> Option<String> {
        if !is_set(attributes, "searchUrl") {
            return None;
        }

        if attributes.get("multiple").is_some_and(truthy) {
            return Some(format!(
                "the select \"{name}\" cannot search on the server and select multiple options"
            ));
        }

        self.depends_on.as_ref().map(|depends_on| {
            format!(
                "the select \"{name}\" cannot search on the server and depend on \"{depends_on}\""
            )
        })
    }

    pub(crate) fn extend_schema(
        &self,
        schema: &mut Map<String, Value>,
        attributes: &Map<String, Value>,
    ) {
        let keys = OptionKeys::of(attributes);

        if let Some(depends_on) = &self.depends_on {
            schema.shift_remove("options");
            schema.insert(
                "dependentOptions".to_owned(),
                json!({
                    "field": depends_on,
                    "options": map_entries(&self.options_per_value, |options| {
                        Value::Array(keys.rows(options))
                    }),
                }),
            );
        } else if let Some(groups) = &self.groups {
            schema.insert(
                "options".to_owned(),
                Value::Array(grouped_rows(groups, &keys)),
            );
        } else if let Some(Value::Object(options)) = schema.get("options") {
            let order: Vec<Value> = options.keys().cloned().map(Value::String).collect();

            schema.insert("optionOrder".to_owned(), Value::Array(order));
        }

        if is_set(schema, "searchUrl") {
            schema.shift_remove("options");
            schema.shift_remove("optionOrder");
        }
    }
}

impl FieldState {
    pub(crate) fn add_select_defaults(&self, attributes: &mut Map<String, Value>, locale: &str) {
        let clearable = attributes.get("clearable").is_some_and(truthy);

        for (attribute, key, applies) in [
            ("clearLabel", "clear", clearable),
            ("searchPlaceholder", "search-placeholder", true),
            ("noResultsLabel", "no-results", true),
            ("choosePlaceholder", "choose-option", true),
        ] {
            if applies && !is_set(attributes, attribute) {
                attributes.insert(attribute.to_owned(), field_translation(locale, key).into());
            }
        }
    }
}

fn grouped_rows(groups: &Value, keys: &OptionKeys<'_>) -> Vec<Value> {
    array_entries(groups)
        .into_iter()
        .flat_map(|(group, options)| {
            keys.rows(options)
                .into_iter()
                .map(move |row| with_group(row, &group))
        })
        .collect()
}

fn with_group(row: Value, group: &str) -> Value {
    let mut row = match row {
        Value::Object(row) => row,
        Value::Array(items) => items
            .into_iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        _ => Map::new(),
    };

    row.insert("group".to_owned(), Value::String(group.to_owned()));

    Value::Object(row)
}

fn map_entries(value: &Value, map: impl Fn(&Value) -> Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(map).collect()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, item)| (key.clone(), map(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}
