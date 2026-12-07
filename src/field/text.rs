use serde_json::Value;

use super::{Field, kind};
use crate::charset::Charset;
use crate::rule::FieldRule;

const INPUT_TYPES: [&str; 4] = ["color", "email", "password", "text"];

pub trait Textfield {}

pub trait TextInput: Textfield {}

impl Textfield for kind::Text {}
impl Textfield for kind::Email {}
impl Textfield for kind::Password {}
impl TextInput for kind::Text {}
impl TextInput for kind::Email {}
impl TextInput for kind::Password {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Autocomplete {
    Enabled(bool),
    Token(String),
}

impl From<bool> for Autocomplete {
    fn from(enabled: bool) -> Self {
        Self::Enabled(enabled)
    }
}

impl From<&str> for Autocomplete {
    fn from(token: &str) -> Self {
        Self::Token(token.to_owned())
    }
}

impl From<String> for Autocomplete {
    fn from(token: String) -> Self {
        Self::Token(token)
    }
}

impl Field<kind::Text> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("text", name)
    }

    pub fn input_type(mut self, input_type: &str) -> Self {
        self.state.field_type = INPUT_TYPES
            .into_iter()
            .find(|allowed| *allowed == input_type)
            .unwrap_or("text");
        self
    }

    pub fn email(self) -> Self {
        self.input_type("email")
    }

    pub fn password(self) -> Self {
        self.input_type("password")
    }
}

impl Field<kind::Email> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("email", name)
    }
}

impl Field<kind::Password> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("password", name)
    }

    pub fn stored(self, stored: bool) -> Self {
        self.attribute("stored", stored)
    }

    pub fn removable(mut self, removable: bool) -> Self {
        self.state.remove_flag = removable.then(|| format!("remove_{}", self.state.name));
        self
    }

    pub fn remove_flag(mut self, flag: impl Into<String>) -> Self {
        self.state.remove_flag = Some(flag.into());
        self
    }
}

impl<K: Textfield> Field<K> {
    pub fn prepend(self, text: impl Into<String>) -> Self {
        self.attribute("prepend", text.into())
    }

    pub fn append(self, text: impl Into<String>) -> Self {
        self.attribute("append", text.into())
    }

    pub fn tooltip(self, content: impl Into<Value>) -> Self {
        self.attribute("tooltip", content)
    }

    pub fn autocomplete(self, autocomplete: impl Into<Autocomplete>) -> Self {
        let value = match autocomplete.into() {
            Autocomplete::Enabled(true) => "on".to_owned(),
            Autocomplete::Enabled(false) => "off".to_owned(),
            Autocomplete::Token(token) => token,
        };

        self.attribute("autocomplete", value)
    }
}

impl<K: TextInput> Field<K> {
    pub fn max_length(mut self, length: u64) -> Self {
        self.state
            .rules
            .push(FieldRule::from(format!("max:{length}")));
        self.attribute("maxlength", length)
    }

    pub fn min_length(mut self, length: u64) -> Self {
        self.state
            .rules
            .push(FieldRule::from(format!("min:{length}")));
        self.attribute("minlength", length)
    }

    pub fn charset(mut self, charset: impl Into<String>) -> Self {
        let charset = charset.into();
        let Ok(rule) = Charset::new(charset.as_str()) else {
            let problem = format!(
                "the charset \"{charset}\" on field \"{}\" is not the inside of a regular expression character class. Pass for example \"0-9\" or \"A-Z0-9\"",
                self.state.name
            );
            self.state.problems.push(problem);

            return self;
        };

        self.state
            .rules
            .retain(|rule| !matches!(rule, FieldRule::Charset(_)));
        self.state.rules.push(FieldRule::Charset(rule));
        self.attribute("charset", charset)
    }

    pub fn uppercase(mut self, uppercase: bool) -> Self {
        if uppercase {
            return self.attribute("uppercase", true);
        }

        self.state.attributes.shift_remove("uppercase");
        self
    }

    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = impl ToString>) -> Self {
        let mut values: Vec<String> = Vec::new();

        for suggestion in suggestions {
            let suggestion = suggestion.to_string();

            if !suggestion.is_empty() && !values.contains(&suggestion) {
                values.push(suggestion);
            }
        }

        if values.is_empty() {
            self.state.attributes.shift_remove("suggestions");
            return self;
        }

        self.attribute("suggestions", values)
    }
}
