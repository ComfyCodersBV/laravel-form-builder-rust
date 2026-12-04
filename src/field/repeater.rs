use serde_json::Value;

use super::{Field, FieldState, FormField, Variant, kind};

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
        match value {
            Value::Array(rows) => Some(Value::Array(
                rows.iter().map(|row| self.prepare_row(row)).collect(),
            )),
            Value::Object(rows) => Some(Value::Object(
                rows.iter()
                    .map(|(key, row)| (key.clone(), self.prepare_row(row)))
                    .collect(),
            )),
            _ => None,
        }
    }

    fn prepare_row(&self, row: &Value) -> Value {
        let Value::Object(fields) = row else {
            return row.clone();
        };

        let mut prepared = fields.clone();

        for child in &self.children {
            let name = child.state.name.as_str();

            let Some(value) = fields.get(name).filter(|_| !name.is_empty()) else {
                continue;
            };

            if let Some(value) = child.state.prepare_value(value) {
                prepared.insert(name.to_owned(), value);
            }
        }

        Value::Object(prepared)
    }
}
