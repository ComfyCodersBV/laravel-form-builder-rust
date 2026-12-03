use serde::Serialize;
use serde_json::Value;

use super::{Field, kind};
use crate::php::{is_array, php_arrays};

pub trait Choice {}

impl Choice for kind::Select {}

impl<K: Choice> Field<K> {
    pub fn options(mut self, options: impl Serialize) -> Self {
        match self.php_array("options", options) {
            Some(options) => self.attribute("options", options),
            None => self,
        }
    }

    pub fn option_label(self, column: impl Into<String>) -> Self {
        self.attribute("optionLabel", column.into())
    }

    pub fn option_value(self, column: impl Into<String>) -> Self {
        self.attribute("optionValue", column.into())
    }

    pub fn searchable(self, searchable: bool) -> Self {
        self.attribute("searchable", searchable)
    }
}

impl<K> Field<K> {
    pub(crate) fn php_array(&mut self, what: &str, value: impl Serialize) -> Option<Value> {
        let problem = match serde_json::to_value(value) {
            Ok(value) if is_array(&value) => return Some(php_arrays(value)),
            Ok(other) => format!("must serialize to a list or a map, not {other}"),
            Err(error) => format!("did not serialize: {error}"),
        };

        let name = &self.state.name;
        self.state
            .problems
            .push(format!("the {what} of field \"{name}\" {problem}"));

        None
    }
}
