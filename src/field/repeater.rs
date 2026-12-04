use serde_json::Value;

use super::{Field, FieldState, FormField, Variant, kind};
use crate::provider::FormSettings;

#[derive(Debug, Clone, Default)]
pub(crate) struct RepeaterOptions {
    pub(crate) children: Vec<FormField>,
}

impl Field<kind::Repeater> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("repeater", name).rules(["array"]);
        field.state.variant = Variant::Repeater(RepeaterOptions::default());
        field
    }

    pub fn field(mut self, field: impl Into<FormField>) -> Self {
        if let Variant::Repeater(repeater) = &mut self.state.variant {
            repeater.children.push(field.into());
        }

        self
    }

    pub fn fields(mut self, fields: impl IntoIterator<Item = impl Into<FormField>>) -> Self {
        if let Variant::Repeater(repeater) = &mut self.state.variant {
            repeater.children = fields.into_iter().map(Into::into).collect();
        }

        self
    }

    pub fn add_action_label(self, label: impl Into<String>) -> Self {
        self.attribute("addActionLabel", label.into())
    }

    pub fn item_label(self, label: impl Into<String>) -> Self {
        self.attribute("itemLabel", label.into())
    }

    pub fn inline(self, inline: bool) -> Self {
        self.attribute("inline", inline)
    }

    pub fn table(self, table: bool) -> Self {
        self.attribute("table", table)
    }

    pub fn min(self, min: i64) -> Self {
        self.attribute("min", min)
    }

    pub fn max(self, max: i64) -> Self {
        self.attribute("max", max)
    }

    pub fn addable(self, addable: bool) -> Self {
        self.attribute("addable", addable)
    }

    pub fn deletable(self, deletable: bool) -> Self {
        self.attribute("deletable", deletable)
    }

    pub fn reorderable(self, reorderable: bool) -> Self {
        self.attribute("reorderable", reorderable)
    }
}

impl RepeaterOptions {
    pub(crate) fn states(&self) -> Vec<&FieldState> {
        self.children.iter().map(|child| &child.state).collect()
    }

    pub(crate) fn value_states(&self) -> Vec<&FieldState> {
        let mut states = Vec::new();

        for child in &self.children {
            child.state.collect_states(&mut states);
        }

        states.retain(|state| state.submits_value());
        states
    }

    pub(crate) fn prepare_rows(&self, value: &Value) -> Option<Value> {
        if !matches!(value, Value::Array(_) | Value::Object(_)) {
            return None;
        }

        let fields = self.value_states();

        map_rows(value.clone(), |row| Ok(prepare_row(&fields, row))).ok()
    }

    pub(crate) fn normalize_rows(
        &self,
        value: Value,
        settings: &FormSettings,
    ) -> Result<Value, String> {
        let fields = self.value_states();

        map_rows(value, |row| normalize_row(&fields, row, settings))
    }
}

fn map_rows(value: Value, map: impl Fn(Value) -> Result<Value, String>) -> Result<Value, String> {
    match value {
        Value::Array(rows) => Ok(Value::Array(
            rows.into_iter().map(map).collect::<Result<_, _>>()?,
        )),
        Value::Object(rows) => Ok(Value::Object(
            rows.into_iter()
                .map(|(key, row)| Ok((key, map(row)?)))
                .collect::<Result<_, String>>()?,
        )),
        other => Ok(other),
    }
}

fn prepare_row(fields: &[&FieldState], row: Value) -> Value {
    let Value::Object(mut row) = row else {
        return row;
    };

    for field in fields {
        let Some(value) = row.get(&field.name).filter(|_| !field.name.is_empty()) else {
            continue;
        };

        if let Some(prepared) = field.prepare_value(value) {
            row.insert(field.name.clone(), prepared);
        }
    }

    Value::Object(row)
}

fn normalize_row(
    fields: &[&FieldState],
    row: Value,
    settings: &FormSettings,
) -> Result<Value, String> {
    let Value::Object(mut row) = row else {
        return Ok(row);
    };

    for field in fields {
        let Some(value) = row.get_mut(&field.name).filter(|_| !field.name.is_empty()) else {
            continue;
        };

        *value = field.normalize_value(std::mem::take(value), settings)?;
    }

    Ok(Value::Object(row))
}
