use serde_json::{Map, Value};

use super::date::{is_set, requires};
use super::{Field, kind};
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::translations::field_translation;

const DEFAULT_STEP: u32 = 15;

impl Field<kind::Time> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("time", name);
        field.state.time_picker = true;
        field.state.rules.push(FieldRule::from("date_format:H:i"));
        field
    }

    pub fn step(self, minutes: i64) -> Self {
        self.attribute("step", minutes.clamp(1, 720))
    }

    pub fn min(mut self, time: impl Into<String>) -> Self {
        let time = time.into();

        self.state
            .rules
            .push(FieldRule::from(format!("after_or_equal:{time}")));
        self.attribute("min", time)
    }

    pub fn max(mut self, time: impl Into<String>) -> Self {
        let time = time.into();

        self.state
            .rules
            .push(FieldRule::from(format!("before_or_equal:{time}")));
        self.attribute("max", time)
    }

    pub fn clearable(self, clearable: bool) -> Self {
        self.attribute("clearable", clearable)
    }
}

pub(crate) fn time_rules(rules: &[FieldRule]) -> Vec<FieldRule> {
    let presence_set = rules
        .iter()
        .any(|rule| matches!(rule.as_named(), Some("required" | "nullable")));

    if presence_set {
        return rules.to_vec();
    }

    std::iter::once(FieldRule::from("nullable"))
        .chain(rules.iter().cloned())
        .collect()
}

pub(crate) fn add_time_defaults(
    attributes: &mut Map<String, Value>,
    rules: &[FieldRule],
    settings: &FormSettings,
) {
    if !is_set(attributes, "step") {
        attributes.insert("step".to_owned(), DEFAULT_STEP.into());
    }

    if !is_set(attributes, "clearable") {
        attributes.insert("clearable".to_owned(), Value::Bool(!requires(rules)));
    }

    if !is_set(attributes, "clearLabel") {
        attributes.insert(
            "clearLabel".to_owned(),
            field_translation(settings.locale(), "clear").into(),
        );
    }
}
