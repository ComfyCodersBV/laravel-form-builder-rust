use serde_json::{Map, Value};

use super::{Field, Variant, kind};
use crate::provider::FormSettings;
use crate::rule::FieldRule;

const MASKED_KEY_PATTERN: &str = "maskedKeyPattern";

impl Field<kind::KeyValue> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("keyvalue", name).attribute(MASKED_KEY_PATTERN, Value::Null);
        field.state.variant = Variant::KeyValue;
        field.state.rules.push(FieldRule::from("array"));
        field
    }

    pub fn key_label(self, label: impl Into<String>) -> Self {
        self.attribute("keyLabel", label.into())
    }

    pub fn value_label(self, label: impl Into<String>) -> Self {
        self.attribute("valueLabel", label.into())
    }

    pub fn key_placeholder(self, placeholder: impl Into<String>) -> Self {
        self.attribute("keyPlaceholder", placeholder.into())
    }

    pub fn value_placeholder(self, placeholder: impl Into<String>) -> Self {
        self.attribute("valuePlaceholder", placeholder.into())
    }

    pub fn masked_value_placeholder(self, placeholder: impl Into<String>) -> Self {
        self.attribute("maskedValuePlaceholder", placeholder.into())
    }

    pub fn masked_key_pattern(self, pattern: impl Into<String>) -> Self {
        self.attribute(MASKED_KEY_PATTERN, pattern.into())
    }

    pub fn add_action_label(self, label: impl Into<String>) -> Self {
        self.attribute("addActionLabel", label.into())
    }

    pub fn editable_keys(self, editable: bool) -> Self {
        self.attribute("editableKeys", editable)
    }

    pub fn editable_values(self, editable: bool) -> Self {
        self.attribute("editableValues", editable)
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

    pub fn readonly_value_keys(self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let keys: Vec<Value> = keys
            .into_iter()
            .map(|key| Value::String(key.into()))
            .collect();

        self.attribute("readonlyValueKeys", keys)
    }
}

pub(crate) fn add_masked_key_pattern(attributes: &mut Map<String, Value>, settings: &FormSettings) {
    if attributes
        .get(MASKED_KEY_PATTERN)
        .is_some_and(|pattern| !pattern.is_null())
    {
        return;
    }

    attributes.insert(
        MASKED_KEY_PATTERN.to_owned(),
        settings.masked_key_pattern().into(),
    );
}
