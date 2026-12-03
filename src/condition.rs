use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::field::FieldState;
use crate::php::php_number_string;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Visibility {
    pub(crate) field: String,
    pub(crate) values: Vec<String>,
}

impl Visibility {
    pub(crate) fn new(field: String, value: Value) -> Result<Self, String> {
        let values = match value {
            Value::Array(values) => values,
            value => vec![value],
        };

        let mut strings: Vec<String> = Vec::new();

        for value in values {
            for text in condition_strings(value)? {
                if !strings.contains(&text) {
                    strings.push(text);
                }
            }
        }

        Ok(Self {
            field,
            values: strings,
        })
    }

    pub(crate) fn to_value(&self) -> Map<String, Value> {
        let mut visibility = Map::new();

        visibility.insert("field".to_owned(), Value::String(self.field.clone()));
        visibility.insert("values".to_owned(), json!(self.values));

        visibility
    }

    pub(crate) fn expression(&self) -> String {
        let values = json!(self.values).to_string();
        let field = json!(self.field).to_string();

        format!(
            "!Array.isArray(form[{field}]) && {values}.includes(String(form[{field}] === '' ? null : (form[{field}] ?? null)))"
        )
    }
}

fn condition_strings(value: Value) -> Result<Vec<String>, String> {
    match value {
        Value::Bool(true) => Ok(vec!["true".to_owned(), "1".to_owned()]),
        Value::Bool(false) => Ok(vec!["false".to_owned(), "0".to_owned()]),
        Value::Null => Ok(vec!["null".to_owned()]),
        Value::String(text) => Ok(vec![text]),
        Value::Number(number) => Ok(vec![php_number_string(&number)]),
        Value::Array(_) | Value::Object(_) => {
            Err("a condition value must be a string, number, boolean or null".to_owned())
        }
    }
}

pub(crate) fn inherited_visibility(fields: &[&FieldState]) -> Vec<Vec<Visibility>> {
    let mut counts: HashMap<&str, usize> = HashMap::new();

    for field in fields {
        *counts.entry(field.name.as_str()).or_default() += 1;
    }

    let holders: HashMap<&str, &Visibility> = fields
        .iter()
        .filter(|field| counts[field.name.as_str()] == 1)
        .filter_map(|field| {
            field
                .visible_when
                .as_ref()
                .map(|visibility| (field.name.as_str(), visibility))
        })
        .collect();

    fields
        .iter()
        .map(|field| {
            let Some(own) = &field.visible_when else {
                return Vec::new();
            };

            hiding_conditions(&own.field, &holders, &mut Vec::new())
                .into_iter()
                .filter(|condition| condition != own && condition.field != field.name)
                .collect()
        })
        .collect()
}

fn hiding_conditions<'a>(
    name: &'a str,
    holders: &HashMap<&str, &'a Visibility>,
    visiting: &mut Vec<&'a str>,
) -> Vec<Visibility> {
    if visiting.contains(&name) {
        return Vec::new();
    }

    let Some(holder) = holders.get(name) else {
        return Vec::new();
    };

    visiting.push(name);

    let mut conditions = vec![(*holder).clone()];
    conditions.extend(hiding_conditions(&holder.field, holders, visiting));

    visiting.pop();

    let mut unique: Vec<Visibility> = Vec::new();

    for condition in conditions {
        if !unique.contains(&condition) {
            unique.push(condition);
        }
    }

    unique
}
