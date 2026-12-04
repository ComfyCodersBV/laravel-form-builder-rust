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

#[derive(Debug, Default)]
pub(crate) struct ConditionChain {
    inherited: HashMap<*const FieldState, Vec<Visibility>>,
}

impl ConditionChain {
    pub(crate) fn apply(fields: &[&FieldState]) -> Self {
        let mut holders: HashMap<&str, Vec<&Visibility>> = HashMap::new();
        let mut conditional: Vec<&FieldState> = Vec::new();
        let mut counts: HashMap<&str, usize> = HashMap::new();

        collect(fields, &[], &mut holders, &mut conditional, &mut counts);

        holders.retain(|name, _| counts.get(name) == Some(&1));

        let inherited = conditional
            .into_iter()
            .filter_map(|field| {
                let own = field.visible_when.as_ref()?;
                let conditions = hiding_conditions(&own.field, &holders, &mut Vec::new())
                    .into_iter()
                    .filter(|condition| condition != own && condition.field != field.name)
                    .collect();

                Some((std::ptr::from_ref(field), conditions))
            })
            .collect();

        Self { inherited }
    }

    pub(crate) fn inherited(&self, field: &FieldState) -> &[Visibility] {
        self.inherited
            .get(&std::ptr::from_ref(field))
            .map_or(&[], Vec::as_slice)
    }
}

fn collect<'a>(
    fields: &[&'a FieldState],
    sections: &[&'a Visibility],
    holders: &mut HashMap<&'a str, Vec<&'a Visibility>>,
    conditional: &mut Vec<&'a FieldState>,
    counts: &mut HashMap<&'a str, usize>,
) {
    for &field in fields {
        let own = field.visible_when.as_ref();

        if own.is_some() {
            conditional.push(field);
        }

        if let Some(children) = field.children() {
            let enclosing: Vec<&Visibility> = sections.iter().copied().chain(own).collect();
            let children: Vec<&FieldState> = children.iter().map(|child| &child.state).collect();

            collect(&children, &enclosing, holders, conditional, counts);

            continue;
        }

        if field.name.is_empty() {
            continue;
        }

        *counts.entry(field.name.as_str()).or_default() += 1;
        holders
            .entry(field.name.as_str())
            .or_default()
            .extend(sections.iter().copied().chain(own));
    }
}

fn hiding_conditions<'a>(
    name: &'a str,
    holders: &HashMap<&str, Vec<&'a Visibility>>,
    visiting: &mut Vec<&'a str>,
) -> Vec<Visibility> {
    if visiting.contains(&name) {
        return Vec::new();
    }

    let Some(visibilities) = holders.get(name) else {
        return Vec::new();
    };

    visiting.push(name);

    let mut conditions = Vec::new();

    for visibility in visibilities {
        conditions.push((*visibility).clone());
        conditions.extend(hiding_conditions(&visibility.field, holders, visiting));
    }

    visiting.pop();

    let mut unique: Vec<Visibility> = Vec::new();

    for condition in conditions {
        if !unique.contains(&condition) {
            unique.push(condition);
        }
    }

    unique
}
