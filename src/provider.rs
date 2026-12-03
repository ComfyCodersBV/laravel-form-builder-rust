use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use serde_json::{Map, Value};

use crate::field::picker_timezone;
use crate::moment::timezone;

const DEFAULT_LOCALE: &str = "en";
const DEFAULT_TIMEZONE: &str = "UTC";
const DEFAULT_MASKED_KEY_PATTERN: &str = "password|secret|token";
const DEFAULT_CURRENCY: &str = "EUR";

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

fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

impl ServiceProvider for FormBuilderServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.instance(self.settings.clone());
    }
}
