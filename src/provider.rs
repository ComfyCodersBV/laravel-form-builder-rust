use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use serde_json::{Map, Value, json};

use crate::field::picker_timezone;
use crate::moment::timezone;
use crate::php::raw_url_encode;

const DEFAULT_LOCALE: &str = "en";
const DEFAULT_TIMEZONE: &str = "UTC";
const DEFAULT_MASKED_KEY_PATTERN: &str = "password|secret|token";
const DEFAULT_CURRENCY: &str = "EUR";
const DEFAULT_EDITOR: &str = "quill";
const EMAIL_PROFILE: &str = "email";
const EMAIL_FEATURES: [&str; 6] = ["bold", "italic", "underline", "link", "list", "blockquote"];
const DEFAULT_RECAPTCHA_ACTION: &str = "submit";
const DEFAULT_RECAPTCHA_SCORE: f64 = 0.5;
const RECAPTCHA_SITE_KEY_VARIABLE: &str = "RECAPTCHA_SITE_KEY";
const RECAPTCHA_SECRET_KEY_VARIABLE: &str = "RECAPTCHA_SECRET_KEY";
const RECAPTCHA_ENABLED_VARIABLE: &str = "RECAPTCHA_ENABLED";
const RECAPTCHA_SCRIPT_URL: &str = "https://www.google.com/recaptcha/api.js";

#[derive(Clone, Default, PartialEq, Eq)]
struct Secret(String);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return formatter.write_str("\"\"");
        }

        formatter.write_str("\"********\"")
    }
}

#[derive(Debug, Clone, Default)]
struct RecaptchaEnvironment {
    site_key: Option<String>,
    secret_key: Option<Secret>,
    enabled: Option<bool>,
}

impl RecaptchaEnvironment {
    fn read(env: &Env) -> Self {
        Self {
            site_key: env.get::<String>(RECAPTCHA_SITE_KEY_VARIABLE),
            secret_key: env.get::<String>(RECAPTCHA_SECRET_KEY_VARIABLE).map(Secret),
            enabled: env
                .get::<String>(RECAPTCHA_ENABLED_VARIABLE)
                .map(|enabled| php_env_truthy(&enabled)),
        }
    }
}

fn php_env_truthy(value: &str) -> bool {
    !matches!(
        value.to_ascii_lowercase().as_str(),
        "false" | "(false)" | "0" | ""
    )
}

#[derive(Debug, Clone)]
pub struct FormSettings {
    theme: Map<String, Value>,
    required_indicator: bool,
    locale: String,
    labels_as_attributes: bool,
    timezone: String,
    date_display_format: Option<String>,
    date_timezone: Option<String>,
    validate_date_bounds: bool,
    week_starts_on: Option<u8>,
    week_numbers: bool,
    marked_dates_url: Option<String>,
    masked_key_pattern: String,
    money_currency: String,
    wysiwyg_default_editor: String,
    wysiwyg_editors: Map<String, Value>,
    wysiwyg_profiles: Vec<(String, Vec<String>)>,
    translatable_locales: Vec<String>,
    translatable_locale_names: Vec<(String, String)>,
    submit_icon: Option<String>,
    recaptcha_site_key: Option<String>,
    recaptcha_secret_key: Secret,
    recaptcha_enabled: bool,
    recaptcha_default_action: String,
    recaptcha_default_score: f64,
}

impl Default for FormSettings {
    fn default() -> Self {
        Self {
            theme: Map::new(),
            required_indicator: true,
            locale: DEFAULT_LOCALE.to_owned(),
            labels_as_attributes: false,
            timezone: DEFAULT_TIMEZONE.to_owned(),
            date_display_format: None,
            date_timezone: None,
            validate_date_bounds: false,
            week_starts_on: None,
            week_numbers: false,
            marked_dates_url: None,
            masked_key_pattern: DEFAULT_MASKED_KEY_PATTERN.to_owned(),
            money_currency: DEFAULT_CURRENCY.to_owned(),
            wysiwyg_default_editor: DEFAULT_EDITOR.to_owned(),
            wysiwyg_editors: default_editors(),
            wysiwyg_profiles: vec![(
                EMAIL_PROFILE.to_owned(),
                EMAIL_FEATURES.map(str::to_owned).to_vec(),
            )],
            translatable_locales: Vec::new(),
            translatable_locale_names: Vec::new(),
            submit_icon: None,
            recaptcha_site_key: Some(String::new()),
            recaptcha_secret_key: Secret::default(),
            recaptcha_enabled: true,
            recaptcha_default_action: DEFAULT_RECAPTCHA_ACTION.to_owned(),
            recaptcha_default_score: DEFAULT_RECAPTCHA_SCORE,
        }
    }
}

impl FormSettings {
    pub fn theme(&self) -> &Map<String, Value> {
        &self.theme
    }

    pub fn required_indicator(&self) -> bool {
        self.required_indicator
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn labels_as_attributes(&self) -> bool {
        self.labels_as_attributes
    }

    pub fn timezone(&self) -> &str {
        &self.timezone
    }

    pub fn date_display_format(&self) -> Option<&str> {
        self.date_display_format.as_deref()
    }

    pub fn date_timezone(&self) -> Option<&str> {
        self.date_timezone.as_deref()
    }

    pub fn validate_date_bounds(&self) -> bool {
        self.validate_date_bounds
    }

    pub fn week_starts_on(&self) -> Option<u8> {
        self.week_starts_on
    }

    pub fn week_numbers(&self) -> bool {
        self.week_numbers
    }

    pub fn marked_dates_url(&self) -> Option<&str> {
        self.marked_dates_url.as_deref()
    }

    pub fn masked_key_pattern(&self) -> &str {
        &self.masked_key_pattern
    }

    pub fn money_currency(&self) -> &str {
        &self.money_currency
    }

    pub fn wysiwyg_default_editor(&self) -> &str {
        &self.wysiwyg_default_editor
    }

    pub fn wysiwyg_editor_options(&self, editor: &str) -> Option<&Value> {
        self.wysiwyg_editors.get(editor)
    }

    pub fn wysiwyg_profile(&self, profile: &str) -> Option<Vec<String>> {
        if let Some((_, features)) = self
            .wysiwyg_profiles
            .iter()
            .find(|(name, _)| name == profile)
        {
            return Some(unique(features));
        }

        (profile == EMAIL_PROFILE).then(|| EMAIL_FEATURES.map(str::to_owned).to_vec())
    }

    pub fn translatable_locales(&self) -> &[String] {
        &self.translatable_locales
    }

    pub fn translatable_locale_name(&self, locale: &str) -> Option<&str> {
        self.translatable_locale_names
            .iter()
            .find(|(known, _)| known == locale)
            .map(|(_, name)| name.as_str())
    }

    pub fn submit_icon(&self) -> Option<&str> {
        self.submit_icon.as_deref()
    }

    pub fn recaptcha_site_key(&self) -> Option<&str> {
        self.recaptcha_site_key.as_deref()
    }

    pub fn has_recaptcha_secret_key(&self) -> bool {
        !self.recaptcha_secret_key.0.is_empty()
    }

    pub(crate) fn recaptcha_secret_key(&self) -> &str {
        &self.recaptcha_secret_key.0
    }

    pub fn recaptcha_enabled(&self) -> bool {
        self.recaptcha_enabled
    }

    pub fn recaptcha_default_action(&self) -> &str {
        &self.recaptcha_default_action
    }

    pub fn recaptcha_default_score(&self) -> f64 {
        self.recaptcha_default_score
    }

    pub fn recaptcha_script(&self) -> String {
        let Some(site_key) = self
            .recaptcha_site_key()
            .filter(|site_key| self.recaptcha_enabled && !site_key.is_empty() && *site_key != "0")
        else {
            return String::new();
        };
        let site_key = raw_url_encode(site_key);

        format!(r#"<script src="{RECAPTCHA_SCRIPT_URL}?render={site_key}"></script>"#)
    }

    pub fn check(&self) -> crate::Result<()> {
        timezone(&self.timezone).map_err(crate::Error::Definition)?;

        if let Some(date_timezone) = &self.date_timezone {
            picker_timezone(date_timezone).map_err(crate::Error::Definition)?;
        }

        Ok(())
    }

    pub async fn current() -> Self {
        laravel::resolve::<Self>()
            .await
            .map(|settings| (*settings).clone())
            .unwrap_or_default()
    }
}

#[must_use]
#[derive(Debug, Clone, Default)]
pub struct FormBuilderServiceProvider {
    settings: FormSettings,
    explicit_recaptcha: RecaptchaEnvironment,
}

impl FormBuilderServiceProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn theme(mut self, key: impl Into<String>, classes: impl Into<String>) -> Self {
        let key = key.into();
        let classes = classes.into();

        if classes.is_empty() {
            self.settings.theme.shift_remove(&key);
            return self;
        }

        self.settings.theme.insert(key, Value::String(classes));
        self
    }

    pub fn settings(&self) -> &FormSettings {
        &self.settings
    }

    pub fn required_indicator(mut self, indicator: bool) -> Self {
        self.settings.required_indicator = indicator;
        self
    }

    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.settings.locale = locale.into();
        self
    }

    pub fn labels_as_attributes(mut self, labels: bool) -> Self {
        self.settings.labels_as_attributes = labels;
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        let timezone = timezone.into();

        self.settings.timezone = if timezone.is_empty() {
            DEFAULT_TIMEZONE.to_owned()
        } else {
            timezone
        };
        self
    }

    pub fn date_display_format(mut self, format: impl Into<String>) -> Self {
        self.settings.date_display_format = non_empty(format.into());
        self
    }

    pub fn date_timezone(mut self, timezone: impl Into<String>) -> Self {
        self.settings.date_timezone = non_empty(timezone.into());
        self
    }

    pub fn validate_date_bounds(mut self, validate: bool) -> Self {
        self.settings.validate_date_bounds = validate;
        self
    }

    pub fn week_starts_on(mut self, day_of_week: i64) -> Self {
        self.settings.week_starts_on = Some(u8::from(day_of_week == 1));
        self
    }

    pub fn week_numbers(mut self, show: bool) -> Self {
        self.settings.week_numbers = show;
        self
    }

    pub fn marked_dates_url(mut self, url: impl Into<String>) -> Self {
        self.settings.marked_dates_url = non_empty(url.into());
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn masked_key_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.settings.masked_key_pattern = pattern.into();
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn money_currency(mut self, currency: impl AsRef<str>) -> Self {
        let currency = currency.as_ref().to_ascii_uppercase();

        self.settings.money_currency = if currency.is_empty() {
            DEFAULT_CURRENCY.to_owned()
        } else {
            currency
        };
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn wysiwyg_editor(mut self, editor: impl Into<String>) -> Self {
        let editor = editor.into();

        self.settings.wysiwyg_default_editor = if editor.is_empty() {
            DEFAULT_EDITOR.to_owned()
        } else {
            editor
        };
        self
    }

    pub fn wysiwyg_editor_options(
        mut self,
        editor: impl Into<String>,
        options: impl Into<Value>,
    ) -> Self {
        let editor = editor.into();

        match options.into() {
            Value::Null => {
                self.settings.wysiwyg_editors.shift_remove(&editor);
            }
            options => {
                self.settings.wysiwyg_editors.insert(editor, options);
            }
        }

        self
    }

    pub fn wysiwyg_profile(
        mut self,
        profile: impl Into<String>,
        features: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let profile = profile.into();
        let features: Vec<String> = features.into_iter().map(Into::into).collect();

        match self
            .settings
            .wysiwyg_profiles
            .iter_mut()
            .find(|(name, _)| *name == profile)
        {
            Some(entry) => entry.1 = features,
            None => self.settings.wysiwyg_profiles.push((profile, features)),
        }

        self
    }
}

impl FormBuilderServiceProvider {
    pub fn translatable_locales(
        mut self,
        locales: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.settings.translatable_locales = locales.into_iter().map(Into::into).collect();
        self
    }

    pub fn translatable_locale_names(
        mut self,
        names: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.settings.translatable_locale_names = names
            .into_iter()
            .map(|(locale, name)| (locale.into(), name.into()))
            .collect();
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn submit_icon(mut self, icon: impl Into<String>) -> Self {
        self.settings.submit_icon = non_empty(icon.into());
        self
    }
}

impl FormBuilderServiceProvider {
    pub fn recaptcha_site_key(mut self, site_key: impl Into<String>) -> Self {
        let site_key = site_key.into();

        self.explicit_recaptcha.site_key = Some(site_key.clone());
        self.settings.recaptcha_site_key = Some(site_key);
        self
    }

    pub fn recaptcha_secret_key(mut self, secret_key: impl Into<String>) -> Self {
        let secret_key = secret_key.into();

        self.explicit_recaptcha.secret_key = Some(Secret(secret_key.clone()));
        self.settings.recaptcha_secret_key = Secret(secret_key);
        self
    }

    pub fn recaptcha_enabled(mut self, enabled: bool) -> Self {
        self.explicit_recaptcha.enabled = Some(enabled);
        self.settings.recaptcha_enabled = enabled;
        self
    }

    pub fn recaptcha_default_action(mut self, action: impl Into<String>) -> Self {
        self.settings.recaptcha_default_action = action.into();
        self
    }

    pub fn recaptcha_default_score(mut self, score: f64) -> Self {
        self.settings.recaptcha_default_score = score;
        self
    }

    fn settings_with(&self, environment: Option<&RecaptchaEnvironment>) -> FormSettings {
        let mut settings = self.settings.clone();
        let explicit = &self.explicit_recaptcha;
        let Some(environment) = environment else {
            return settings;
        };

        if let Some(site_key) = environment
            .site_key
            .clone()
            .filter(|_| explicit.site_key.is_none())
        {
            settings.recaptcha_site_key = Some(site_key);
        }

        if let Some(secret_key) = environment
            .secret_key
            .clone()
            .filter(|_| explicit.secret_key.is_none())
        {
            settings.recaptcha_secret_key = secret_key;
        }

        if let Some(enabled) = environment.enabled.filter(|_| explicit.enabled.is_none()) {
            settings.recaptcha_enabled = enabled;
        }

        settings
    }
}

fn unique(features: &[String]) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();

    for feature in features {
        if !unique.contains(feature) {
            unique.push(feature.clone());
        }
    }

    unique
}

fn default_editors() -> Map<String, Value> {
    let mut editors = Map::new();

    editors.insert(
        DEFAULT_EDITOR.to_owned(),
        json!({
            "theme": "snow",
            "showSourceButton": true,
            "modules": {
                "toolbar": [
                    [{ "font": [] }, { "size": [] }],
                    ["bold", "italic", "underline", "strike"],
                    [{ "color": [] }, { "background": [] }],
                    [{ "script": "super" }, { "script": "sub" }],
                    [{ "header": "1" }, { "header": "2" }, "blockquote", "code-block"],
                    [{ "list": "ordered" }, { "list": "bullet" }, { "indent": "-1" }, { "indent": "+1" }],
                    ["direction", { "align": [] }],
                    ["link", "image", "video", "formula"],
                    ["clean"],
                ],
            },
        }),
    );

    editors
}

fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

impl ServiceProvider for FormBuilderServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(RecaptchaEnvironment::read(env));
    }

    fn register(&self, app: &mut Registrar) {
        let settings = self.settings_with(app.config().get::<RecaptchaEnvironment>());

        app.instance(settings);
    }
}
