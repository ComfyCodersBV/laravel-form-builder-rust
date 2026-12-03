use serde_json::Value;

use super::{Field, kind};

pub trait Checkable {}

impl Checkable for kind::Checkbox {}
impl Checkable for kind::Radio {}
impl Checkable for kind::Toggle {}

impl<K: Checkable> Field<K> {
    pub fn value(self, value: impl Into<Value>) -> Self {
        self.attribute("value", value)
    }

    pub fn false_value(self, value: impl Into<Value>) -> Self {
        self.attribute("falseValue", value)
    }
}

impl Field<kind::Checkbox> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("checkbox", name).value("1").false_value("0")
    }

    pub fn checkbox_label(self, label: impl Into<String>) -> Self {
        self.attribute("checkboxLabel", label.into())
    }

    pub fn checked(self, checked: bool) -> Self {
        if !checked {
            return self;
        }

        self.default(true)
    }
}

impl Field<kind::Toggle> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("toggle", name).value("1").false_value("0")
    }

    pub fn on(self, on: bool) -> Self {
        if !on {
            return self;
        }

        self.default("1")
    }
}
