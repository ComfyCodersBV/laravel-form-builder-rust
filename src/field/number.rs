use std::fmt;

use serde_json::Value;

use super::{Field, Textfield, kind};
use crate::php::php_float_string;
use crate::rule::FieldRule;

impl Textfield for kind::Number {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberValue {
    Integer(i64),
    Float(f64),
}

impl From<i32> for NumberValue {
    fn from(value: i32) -> Self {
        Self::Integer(value.into())
    }
}

impl From<i64> for NumberValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<u32> for NumberValue {
    fn from(value: u32) -> Self {
        Self::Integer(value.into())
    }
}

impl From<f64> for NumberValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<NumberValue> for Value {
    fn from(value: NumberValue) -> Self {
        match value {
            NumberValue::Integer(integer) => integer.into(),
            NumberValue::Float(float) => float.into(),
        }
    }
}

impl fmt::Display for NumberValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(integer) => write!(formatter, "{integer}"),
            Self::Float(float) => formatter.write_str(&php_float_string(*float)),
        }
    }
}

impl Field<kind::Number> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("number", name);
        field.state.step_labels = true;
        field
    }

    pub fn min_value(mut self, value: impl Into<NumberValue>) -> Self {
        let value = value.into();

        self.add_numeric_rules();
        self.state
            .rules
            .push(FieldRule::from(format!("min:{value}")));
        self.attribute("min", value)
    }

    pub fn max_value(mut self, value: impl Into<NumberValue>) -> Self {
        let value = value.into();

        self.add_numeric_rules();
        self.state
            .rules
            .push(FieldRule::from(format!("max:{value}")));
        self.attribute("max", value)
    }

    pub fn step(self, step: impl Into<Value>) -> Self {
        self.attribute("step", step)
    }

    pub fn stepper(self, stepper: bool) -> Self {
        self.attribute("stepper", stepper)
    }

    pub fn unsigned(self) -> Self {
        self.min_value(0)
    }

    fn add_numeric_rules(&mut self) {
        for rule in ["nullable", "numeric"] {
            let rule = FieldRule::from(rule);

            if !self.state.rules.contains(&rule) {
                self.state.rules.push(rule);
            }
        }
    }
}
