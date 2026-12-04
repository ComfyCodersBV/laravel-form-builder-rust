use serde_json::{Map, Value};

use super::{Field, Variant, kind};
use crate::php::php_float_string;
use crate::provider::FormSettings;
use crate::rule::FieldRule;

#[derive(Debug, Clone, Default)]
pub(crate) struct RecaptchaOptions {
    action: Option<String>,
    min_score: Option<f64>,
    site_key: Option<String>,
}

impl Field<kind::Recaptcha> {
    pub const DEFAULT_NAME: &'static str = "g-recaptcha-response";

    pub fn make() -> Self {
        Self::named(Self::DEFAULT_NAME)
    }

    pub fn named(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("recaptcha", name);
        field.state.variant = Variant::Recaptcha(RecaptchaOptions::default());
        field
    }

    pub fn action(self, action: impl Into<String>) -> Self {
        self.with_recaptcha(|recaptcha| recaptcha.action = Some(action.into()))
    }

    pub fn min_score(self, min_score: f64) -> Self {
        self.with_recaptcha(|recaptcha| recaptcha.min_score = Some(min_score))
    }

    pub fn site_key(self, site_key: impl Into<String>) -> Self {
        self.with_recaptcha(|recaptcha| recaptcha.site_key = Some(site_key.into()))
    }

    fn with_recaptcha(mut self, change: impl FnOnce(&mut RecaptchaOptions)) -> Self {
        if let Variant::Recaptcha(recaptcha) = &mut self.state.variant {
            change(recaptcha);
        }

        self
    }
}

impl RecaptchaOptions {
    pub(crate) fn rules(&self, settings: &FormSettings) -> Vec<FieldRule> {
        let action = self.resolved_action(settings);
        let min_score = self
            .min_score
            .unwrap_or_else(|| settings.recaptcha_default_score());

        vec![FieldRule::from(format!(
            "recaptcha:{action},{}",
            php_float_string(min_score)
        ))]
    }

    pub(crate) fn extend_schema(&self, schema: &mut Map<String, Value>, settings: &FormSettings) {
        let action = self.resolved_action(settings);
        let site_key = self
            .site_key
            .as_deref()
            .or_else(|| settings.recaptcha_site_key());

        schema.insert("action".to_owned(), Value::String(action.to_owned()));
        schema.insert("siteKey".to_owned(), site_key.into());
    }

    fn resolved_action<'a>(&'a self, settings: &'a FormSettings) -> &'a str {
        self.action
            .as_deref()
            .unwrap_or_else(|| settings.recaptcha_default_action())
    }
}
