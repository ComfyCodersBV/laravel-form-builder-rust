use serde_json::Value;

use super::{Field, Variant, kind};
use crate::php::php_number_string;

impl Field<kind::Display> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("display", name);
        field.state.variant = Variant::Display;
        field
    }

    pub fn content(mut self, content: impl Into<Value>) -> Self {
        let text = match content.into() {
            Value::Null => {
                self.state.attributes.shift_remove("content");
                return self;
            }
            Value::String(text) => text,
            Value::Number(number) => php_number_string(&number),
            other => {
                let problem = format!(
                    "the content of display field \"{}\" must be a text or a number, not {other}",
                    self.state.name
                );
                self.state.problems.push(problem);

                return self;
            }
        };

        self.attribute("content", text)
    }

    pub fn expression(self, expression: impl Into<String>) -> Self {
        self.attribute("expression", expression.into())
    }
}
