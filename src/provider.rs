use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use serde_json::{Map, Value};

const DEFAULT_LOCALE: &str = "en";

#[derive(Debug, Clone)]
pub struct FormSettings {
    theme: Map<String, Value>,
    required_indicator: bool,
    locale: String,
    labels_as_attributes: bool,
}

impl Default for FormSettings {
    fn default() -> Self {
        Self {
            theme: Map::new(),
            required_indicator: true,
            locale: DEFAULT_LOCALE.to_owned(),
            labels_as_attributes: false,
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

impl ServiceProvider for FormBuilderServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.instance(self.settings.clone());
    }
}
