use serde_json::{Map, Value};

use super::{Field, Variant, kind};
use crate::html::strip_tags;
use crate::provider::FormSettings;
use crate::safe_href::SafeHref;
use crate::translations::button_translation;

const PHP_TRIMMED: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\x0B'];

pub trait Clickable {}

impl Clickable for kind::Button {}
impl Clickable for kind::Submit {}
impl Clickable for kind::DeleteButton {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ButtonKind {
    #[default]
    Plain,
    Submit,
    Delete,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ButtonOptions {
    kind: ButtonKind,
    pub(crate) label_html: Option<String>,
    cancel_label: Option<String>,
    confirm_title: Option<String>,
    confirm_message: Option<String>,
    delete_url: Option<String>,
    variant: Option<String>,
    aria_label: Option<String>,
    label_expression: Option<String>,
    disabled_if: Option<String>,
    emit: Option<String>,
    icon: Option<String>,
    icon_set: bool,
}

impl Field<kind::Button> {
    pub fn make() -> Self {
        Self::named("")
    }

    pub fn named(name: impl Into<String>) -> Self {
        Self::button("button", ButtonKind::Plain, name)
    }

    pub fn emit(mut self, event: impl Into<String>) -> Self {
        let event = event.into();

        if event.trim().is_empty() {
            let problem = format!(
                "the button \"{}\" emits an event without a name. Pass a name, for example .emit(\"make-rows\")",
                self.display_name()
            );
            self.state.problems.push(problem);

            return self;
        }

        self.with_button(|button| button.emit = Some(event))
    }
}

impl Field<kind::Submit> {
    pub fn make() -> Self {
        Self::named("")
    }

    pub fn named(name: impl Into<String>) -> Self {
        Self::button("submit", ButtonKind::Submit, name)
    }
}

impl Field<kind::DeleteButton> {
    pub fn make() -> Self {
        Self::named("")
    }

    pub fn named(name: impl Into<String>) -> Self {
        Self::button("delete", ButtonKind::Delete, name)
    }
}

impl<K: Clickable> Field<K> {
    fn button(field_type: &'static str, kind: ButtonKind, name: impl Into<String>) -> Self {
        let mut field = Self::of_type(field_type, name);
        field.state.variant = Variant::Button(Box::new(ButtonOptions {
            kind,
            ..ButtonOptions::default()
        }));
        field
    }

    pub fn label_html(mut self, html: impl Into<String>) -> Self {
        let html = html.into();
        let text = strip_tags(&html).trim_matches(PHP_TRIMMED).to_owned();

        self.state.label = (!text.is_empty()).then_some(text);
        self.with_button(|button| button.label_html = Some(html))
    }

    pub fn aria_label(self, label: impl Into<String>) -> Self {
        self.with_button(|button| button.aria_label = Some(label.into()))
    }

    pub fn label_expression(self, expression: impl Into<String>) -> Self {
        self.with_button(|button| button.label_expression = Some(expression.into()))
    }

    pub fn disabled_if(self, expression: impl Into<String>) -> Self {
        self.with_button(|button| button.disabled_if = Some(expression.into()))
    }

    pub fn icon(self, name: impl Into<String>) -> Self {
        let name = name.into();

        self.with_button(|button| {
            button.icon = (!name.is_empty()).then_some(name);
            button.icon_set = true;
        })
    }

    pub fn cancel_label(self, label: impl Into<String>) -> Self {
        self.with_button(|button| button.cancel_label = Some(label.into()))
    }

    pub fn confirm_title(self, title: impl Into<String>) -> Self {
        self.with_button(|button| button.confirm_title = Some(title.into()))
    }

    pub fn confirm_message(self, message: impl Into<String>) -> Self {
        self.with_button(|button| button.confirm_message = Some(message.into()))
    }

    pub fn delete_url(self, url: impl Into<String>) -> Self {
        self.with_button(|button| button.delete_url = Some(url.into()))
    }

    pub fn variant(self, variant: impl Into<String>) -> Self {
        self.with_button(|button| button.variant = Some(variant.into()))
    }

    fn with_button(mut self, change: impl FnOnce(&mut ButtonOptions)) -> Self {
        if let Variant::Button(button) = &mut self.state.variant {
            change(button);
        }

        self
    }

    fn display_name(&self) -> &str {
        if self.state.name.is_empty() {
            return "button";
        }

        &self.state.name
    }
}

impl ButtonOptions {
    pub(crate) fn problem(&self, name: &str) -> Option<String> {
        let (Some(event), Some(_)) = (&self.emit, &self.delete_url) else {
            return None;
        };

        let name = if name.is_empty() { "button" } else { name };

        Some(format!(
            "the button \"{name}\" has a delete URL and emits \"{event}\". A button with a delete URL sends the DELETE request itself and never emits. Drop one of the two"
        ))
    }

    pub(crate) fn extend_schema(
        &self,
        schema: &mut Map<String, Value>,
        label: Option<&str>,
        settings: &FormSettings,
    ) {
        let locale = settings.locale();
        let translated = |key: &str| Some(button_translation(locale, key));
        let mut label = label.map(str::to_owned);
        let mut cancel_label = self.cancel_label.clone();
        let mut confirm_title = self.confirm_title.clone();
        let mut confirm_message = self.confirm_message.clone();

        match self.kind {
            ButtonKind::Submit => label = label.or_else(|| translated("save")),
            ButtonKind::Delete => {
                label = label.or_else(|| translated("delete"));
                cancel_label = cancel_label.or_else(|| translated("cancel"));
                confirm_title = confirm_title.or_else(|| translated("confirm-title"));
                confirm_message = confirm_message.or_else(|| translated("confirm-message"));
            }
            ButtonKind::Plain => {}
        }

        if confirm_title.is_some() || confirm_message.is_some() {
            cancel_label = cancel_label.or_else(|| translated("cancel"));
        }

        schema.insert("label".to_owned(), label.into());

        let extras = [
            ("cancelLabel", cancel_label),
            ("confirmTitle", confirm_title),
            ("confirmMessage", confirm_message),
            (
                "deleteUrl",
                self.delete_url.clone().filter(|url| SafeHref::is_safe(url)),
            ),
            ("variant", self.variant.clone()),
            ("labelHtml", self.label_html.clone()),
            ("ariaLabel", self.aria_label.clone()),
            ("labelExpression", self.label_expression.clone()),
            ("disabledIf", self.disabled_if.clone()),
            ("emit", self.emit.clone()),
            ("icon", self.resolved_icon(settings)),
        ];

        for (key, value) in extras {
            let Some(value) = value.filter(|value| is_kept(value)) else {
                continue;
            };

            schema.insert(key.to_owned(), Value::String(value));
        }
    }

    fn resolved_icon(&self, settings: &FormSettings) -> Option<String> {
        if self.kind != ButtonKind::Submit || self.icon_set {
            return self.icon.clone();
        }

        settings.submit_icon().map(str::to_owned)
    }
}

fn is_kept(value: &str) -> bool {
    !value.is_empty() && value != "0"
}
