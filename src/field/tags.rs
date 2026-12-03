use serde_json::Value;

use super::{Field, Variant, kind};
use crate::php::{loosely_equal, php_string};
use crate::rule::FieldRule;

const SEPARATORS: [char; 4] = [',', ';', '\r', '\n'];

const PHP_TRIMMED: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

#[derive(Debug, Clone, Default)]
pub(crate) struct TagsOptions {
    emails: bool,
    max: Option<i64>,
}

impl Field<kind::Tags> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("tags", name);
        field.state.variant = Variant::Tags(TagsOptions::default());
        field
    }

    pub fn emails(mut self, emails: bool) -> Self {
        self = self.with_tags(|tags| tags.emails = emails);

        if emails {
            return self.attribute("emails", true);
        }

        self.state.attributes.shift_remove("emails");
        self
    }

    pub fn suggestions(mut self, url: impl Into<String>) -> Self {
        let url = url.into();

        if url.is_empty() {
            self.state.attributes.shift_remove("suggestionsUrl");
            return self;
        }

        self.attribute("suggestionsUrl", url)
    }

    pub fn max(self, max: i64) -> Self {
        let max = max.max(1);

        self.with_tags(|tags| tags.max = Some(max))
            .attribute("max", max)
    }

    fn with_tags(mut self, change: impl FnOnce(&mut TagsOptions)) -> Self {
        if let Variant::Tags(tags) = &mut self.state.variant {
            change(tags);
        }

        self
    }
}

impl TagsOptions {
    pub(crate) fn rules(&self, rules: &[FieldRule]) -> Vec<FieldRule> {
        let presence = if rules.iter().any(|rule| rule.as_named() == Some("required")) {
            "required"
        } else {
            "nullable"
        };
        let mut combined: Vec<FieldRule> = Vec::new();

        for rule in [FieldRule::from(presence), FieldRule::from("array")]
            .into_iter()
            .chain(self.max.map(|max| FieldRule::from(format!("max:{max}"))))
            .chain(rules.iter().cloned())
        {
            if !combined.contains(&rule) {
                combined.push(rule);
            }
        }

        combined
    }

    pub(crate) fn entry_rules(&self) -> Vec<FieldRule> {
        std::iter::once(FieldRule::from("string"))
            .chain(self.emails.then(|| FieldRule::from("email:rfc")))
            .collect()
    }
}

pub(crate) fn split_tags(value: Value) -> Value {
    match value {
        Value::String(text) => tag_list(
            text.split(SEPARATORS)
                .map(|entry| Value::String(entry.to_owned()))
                .collect(),
        ),
        other => other,
    }
}

pub(crate) fn normalize_tags(value: Value) -> Value {
    match value {
        Value::Null => Value::Array(Vec::new()),
        Value::String(text) if text.is_empty() => Value::Array(Vec::new()),
        Value::String(_) => split_tags(value),
        Value::Array(entries) => tag_list(entries),
        Value::Object(entries) => tag_list(entries.into_iter().map(|(_, entry)| entry).collect()),
        other => other,
    }
}

fn tag_list(entries: Vec<Value>) -> Value {
    let mut tags: Vec<Value> = Vec::new();

    for entry in entries {
        if !matches!(entry, Value::String(_) | Value::Number(_)) {
            continue;
        }

        let tag = Value::String(php_string(&entry).trim_matches(PHP_TRIMMED).to_owned());

        if tag == Value::String(String::new())
            || tags.iter().any(|existing| loosely_equal(existing, &tag))
        {
            continue;
        }

        tags.push(tag);
    }

    Value::Array(tags)
}
