use serde::Serialize;
use serde_json::Value;

use super::{Field, kind};
use crate::php::{is_array, php_arrays};

pub trait Choice {}

impl Choice for kind::Select {}
impl Choice for kind::Radio {}
impl Choice for kind::Checkboxes {}

pub trait Inline {}

impl Inline for kind::Radio {}
impl Inline for kind::Checkboxes {}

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

impl<K: Inline> Field<K> {
    pub fn inline(self, inline: bool) -> Self {
        self.attribute("inline", inline)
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

impl Field<kind::Checkboxes> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("checkboxes", name)
    }

    pub fn buttons(self, buttons: bool) -> Self {
        self.attribute("buttons", buttons)
    }

    pub fn columns(
        mut self,
        columns: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        let columns: Vec<Value> = columns
            .into_iter()
            .map(|(key, label)| serde_json::json!({ "key": key.into(), "label": label.into() }))
            .collect();

        if columns.is_empty() {
            self.state.attributes.shift_remove("optionColumns");
            return self;
        }

        self.attribute("optionColumns", columns)
    }

    pub fn select_all(mut self, select_all: bool) -> Self {
        if select_all {
            return self.attribute("selectAll", true);
        }

        self.state.attributes.shift_remove("selectAll");
        self
    }
}
