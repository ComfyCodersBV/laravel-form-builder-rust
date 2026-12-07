use laravel::validation::regex::Regex;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::validation::pcre::rust_pattern;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charset {
    charset: String,
}

impl Charset {
    pub fn new(charset: impl Into<String>) -> Result<Self> {
        let charset = Self {
            charset: charset.into(),
        };

        if charset.charset.is_empty() || charset.regex().is_none() {
            return Err(Error::Definition(format!(
                "the charset \"{}\" is not the inside of a regular expression character class. Pass for example \"0-9\" or \"A-Z0-9\"",
                charset.charset
            )));
        }

        Ok(charset)
    }

    pub fn charset(&self) -> &str {
        &self.charset
    }

    pub(crate) fn regex(&self) -> Option<Regex> {
        let pattern = rust_pattern(&format!("/^[{}]*$/u", escaped_slashes(&self.charset))).ok()?;

        Regex::new(&pattern).ok()
    }
}

fn escaped_slashes(charset: &str) -> String {
    let mut escaped = String::with_capacity(charset.len());
    let mut previous = None;

    for character in charset.chars() {
        if character == '/' && previous != Some('\\') {
            escaped.push('\\');
        }

        escaped.push(character);
        previous = Some(character);
    }

    escaped
}

impl Serialize for Charset {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("charset", &self.charset)?;
        map.end()
    }
}
