use std::collections::HashSet;

use serde_json::Value;

use super::{Field, Variant, kind};
use crate::php::{PhpNumber, php_number, php_string};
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
    let mut seen_texts: HashSet<String> = HashSet::new();
    let mut seen_numbers = SeenNumbers::default();

    for entry in entries {
        if !matches!(entry, Value::String(_) | Value::Number(_)) {
            continue;
        }

        let tag = php_string(&entry).trim_matches(PHP_TRIMMED).to_owned();

        if tag.is_empty() || seen_texts.contains(&tag) {
            continue;
        }

        if let Some(number) = php_number(&tag) {
            if seen_numbers.contains(number) {
                continue;
            }

            seen_numbers.insert(number);
        }

        seen_texts.insert(tag.clone());
        tags.push(Value::String(tag));
    }

    Value::Array(tags)
}

#[derive(Default)]
struct SeenNumbers {
    integers: HashSet<i64>,
    integers_as_floats: HashSet<u64>,
    floats: HashSet<u64>,
    overflowed: HashSet<u64>,
}

impl SeenNumbers {
    fn contains(&self, number: PhpNumber) -> bool {
        match number {
            PhpNumber::Integer(integer) => {
                self.integers.contains(&integer) || self.floats.contains(&float_key(integer as f64))
            }
            PhpNumber::Float(float) if float.is_finite() => {
                let key = float_key(float);

                self.integers_as_floats.contains(&key)
                    || self.floats.contains(&key)
                    || self.overflowed.contains(&key)
            }
            PhpNumber::Overflowed(float) if float.is_finite() => {
                self.floats.contains(&float_key(float))
            }
            PhpNumber::Float(_) | PhpNumber::Overflowed(_) => false,
        }
    }

    fn insert(&mut self, number: PhpNumber) {
        match number {
            PhpNumber::Integer(integer) => {
                self.integers.insert(integer);
                self.integers_as_floats.insert(float_key(integer as f64));
            }
            PhpNumber::Float(float) if float.is_finite() => {
                self.floats.insert(float_key(float));
            }
            PhpNumber::Overflowed(float) if float.is_finite() => {
                self.overflowed.insert(float_key(float));
            }
            PhpNumber::Float(_) | PhpNumber::Overflowed(_) => {}
        }
    }
}

fn float_key(float: f64) -> u64 {
    (float + 0.0).to_bits()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::normalize_tags;
    use crate::php::loosely_equal_strings;

    #[test]
    fn tags_are_deduplicated_with_loose_comparison() {
        assert_eq!(
            normalize_tags(json!([
                "1", " 01", "1.0", "abc", "ABC", "abc", 2, "2e0", "x", ""
            ])),
            json!(["1", "abc", "ABC", "2", "x"])
        );
    }

    #[test]
    fn large_numeric_tags_are_compared_like_php_8() {
        assert_eq!(
            normalize_tags(json!([
                "9007199254740992",
                "9007199254740993",
                "9007199254740992.0",
                "9223372036854775808",
                "9223372036854775809",
                "09223372036854775808",
                "9.223372036854775808e18",
                "9223372036854775807",
                "1e999",
                "2e999",
                "1e999"
            ])),
            json!([
                "9007199254740992",
                "9007199254740993",
                "9223372036854775808",
                "9223372036854775809",
                "09223372036854775808",
                "9223372036854775807",
                "1e999",
                "2e999"
            ])
        );
    }

    #[test]
    fn the_fast_path_keeps_the_same_tags_as_comparing_every_pair() {
        let entries = [
            "1",
            "01",
            "1.0",
            "+1",
            "-0",
            "0",
            "0.0",
            "1e3",
            "1000",
            "abc",
            "ABC",
            "9007199254740992",
            "9007199254740993",
            "9007199254740993.0",
            "9223372036854775807",
            "09223372036854775807",
            "9223372036854775808",
            "9223372036854775808.0",
            "09223372036854775808",
            "-9223372036854775809",
            "-9223372036854775809.0",
            "1e999",
            "1E999",
            "-1e999",
        ];
        let mut expected: Vec<&str> = Vec::new();

        for entry in entries {
            if !expected
                .iter()
                .any(|kept| loosely_equal_strings(kept, entry))
            {
                expected.push(entry);
            }
        }

        assert_eq!(normalize_tags(json!(entries)), json!(expected));
        assert_eq!(
            normalize_tags(json!(entries)),
            json!([
                "1",
                "-0",
                "1e3",
                "abc",
                "ABC",
                "9007199254740992",
                "9007199254740993",
                "9223372036854775807",
                "9223372036854775808",
                "09223372036854775808",
                "-9223372036854775809",
                "1e999",
                "1E999",
                "-1e999"
            ])
        );
    }
}
