use serde_json::{Map, Value};

use super::{Field, Variant, kind};
use crate::provider::FormSettings;

const EDITOR: &str = "editor";
const OPTIONS: &str = "options";

#[derive(Debug, Clone, Default)]
pub(crate) struct WysiwygOptions {
    explicit_options: bool,
    profile: Option<String>,
}

impl Field<kind::Wysiwyg> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("wysiwyg", name)
            .attribute(EDITOR, Value::Null)
            .attribute(OPTIONS, Value::Null);
        field.state.variant = Variant::Wysiwyg(WysiwygOptions::default());
        field
    }

    pub fn editor(self, editor: impl Into<String>) -> Self {
        self.attribute(EDITOR, editor.into())
    }

    pub fn options(mut self, options: impl Into<Value>) -> Self {
        if let Variant::Wysiwyg(wysiwyg) = &mut self.state.variant {
            wysiwyg.explicit_options = true;
        }

        self.attribute(OPTIONS, options)
    }

    pub fn profile(mut self, profile: impl Into<String>) -> Self {
        if let Variant::Wysiwyg(wysiwyg) = &mut self.state.variant {
            wysiwyg.profile = Some(profile.into());
        }

        self
    }
}

impl WysiwygOptions {
    pub(crate) fn add_defaults(
        &self,
        attributes: &mut Map<String, Value>,
        settings: &FormSettings,
    ) {
        if attributes.get(EDITOR).is_none_or(Value::is_null) {
            attributes.insert(
                EDITOR.to_owned(),
                Value::String(settings.wysiwyg_default_editor().to_owned()),
            );
        }

        if self.explicit_options {
            return;
        }

        let editor = attributes
            .get(EDITOR)
            .and_then(Value::as_str)
            .unwrap_or_else(|| settings.wysiwyg_default_editor());

        match settings.wysiwyg_editor_options(editor) {
            Some(options) => {
                attributes.insert(OPTIONS.to_owned(), options.clone());
            }
            None => {
                attributes.shift_remove(OPTIONS);
            }
        }
    }

    pub(crate) fn problem(&self, name: &str, settings: &FormSettings) -> Option<String> {
        let profile = self.profile.as_deref()?;

        if settings.wysiwyg_profile(profile).is_some() {
            return None;
        }

        Some(format!(
            "the WYSIWYG profile \"{profile}\" of field \"{name}\" is not defined. Add it with FormBuilderServiceProvider::wysiwyg_profile()"
        ))
    }

    pub(crate) fn extend_schema(&self, schema: &mut Map<String, Value>, settings: &FormSettings) {
        let Some(profile) = &self.profile else {
            return;
        };

        let features = settings.wysiwyg_profile(profile).unwrap_or_default();
        let options = match schema.get(OPTIONS) {
            Some(options) if self.explicit_options => options.clone(),
            _ => Value::Array(Vec::new()),
        };

        schema.insert("profile".to_owned(), Value::String(profile.clone()));
        schema.insert("features".to_owned(), features.into());
        schema.insert(OPTIONS.to_owned(), options);
    }
}
