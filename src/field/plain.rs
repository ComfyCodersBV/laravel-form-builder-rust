use super::{Field, kind};

impl Field<kind::Textarea> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("textarea", name)
    }

    pub fn rows(self, rows: u32) -> Self {
        self.attribute("rows", rows.max(1))
    }
}

impl Field<kind::Hidden> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("hidden", name)
    }
}

impl Field<kind::Color> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::of_type("color", name)
    }
}
