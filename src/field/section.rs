use super::{Field, FormField, Variant, kind, normalize_columns};
use crate::html::escape;

pub trait Container {}

impl Container for kind::Section {}
impl Container for kind::Step {}

#[derive(Debug, Clone, Default)]
pub(crate) struct SectionOptions {
    pub(crate) children: Vec<FormField>,
}

impl Field<kind::Section> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::container("section", name)
    }
}

impl Field<kind::Step> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::container("step", name)
    }
}

impl<K: Container> Field<K> {
    fn container(field_type: &'static str, name: impl Into<String>) -> Self {
        let mut field = Self::of_type(field_type, name);
        field.state.variant = Variant::Section(SectionOptions::default());
        field
    }

    pub fn title(self, title: impl Into<String>) -> Self {
        self.attribute("title", title.into())
    }

    pub fn description(self, description: impl AsRef<str>) -> Self {
        self.attribute("description", escape(description.as_ref()))
    }

    pub fn description_html(self, html: impl Into<String>) -> Self {
        self.attribute("description", html.into())
    }

    pub fn columns(self, columns: u32) -> Self {
        self.attribute("columns", normalize_columns(columns))
    }

    pub fn field(self, field: impl Into<FormField>) -> Self {
        self.fields([field])
    }

    pub fn fields(mut self, fields: impl IntoIterator<Item = impl Into<FormField>>) -> Self {
        if let Variant::Section(section) = &mut self.state.variant {
            section.children.extend(fields.into_iter().map(Into::into));
        }

        self
    }
}
