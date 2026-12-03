use serde_json::{Map, Value, json};

use super::{Field, FieldState, FormField, Variant, kind};
use crate::condition::ConditionChain;
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::translations::{field_translation, locale_name_translation};

const NAME_LANGUAGES: [&str; 2] = ["en", "nl"];

#[derive(Debug, Clone, Default)]
pub(crate) struct TranslatableOptions {
    locales: Vec<String>,
    locale_labels: Vec<(String, String)>,
    default_locale: Option<String>,
    pub(crate) required: bool,
    required_locales: Option<Vec<String>>,
    inner: Option<Box<FieldState>>,
}

impl Field<kind::Translatable> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("translatable", name);
        field.state.variant = Variant::Translatable(Box::default());
        field
    }

    pub fn locales(self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut unique: Vec<String> = Vec::new();

        for locale in locales.into_iter().map(Into::into) {
            if !unique.contains(&locale) {
                unique.push(locale);
            }
        }

        self.with_translatable(|translatable| translatable.locales = unique)
    }

    pub fn locale_labels(
        self,
        labels: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        let labels: Vec<(String, String)> = labels
            .into_iter()
            .map(|(locale, label)| (locale.into(), label.into()))
            .collect();

        self.with_translatable(|translatable| {
            for (locale, label) in labels {
                match translatable
                    .locale_labels
                    .iter_mut()
                    .find(|(existing, _)| *existing == locale)
                {
                    Some(entry) => entry.1 = label,
                    None => translatable.locale_labels.push((locale, label)),
                }
            }
        })
    }

    pub fn default_locale(self, locale: impl Into<String>) -> Self {
        let locale = locale.into();

        self.with_translatable(|translatable| translatable.default_locale = Some(locale))
    }

    pub fn field(mut self, field: impl Into<FormField>) -> Self {
        let inner = field.into().state;

        self.state.problems.extend(inner.problems.iter().cloned());
        self.with_translatable(|translatable| translatable.inner = Some(Box::new(inner)))
    }

    pub fn required_locales(self, locales: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let locales: Vec<String> = locales.into_iter().map(Into::into).collect();

        self.with_translatable(|translatable| {
            translatable.required = !locales.is_empty();
            translatable.required_locales = Some(locales);
        })
    }

    pub fn stacked(self, stacked: bool) -> Self {
        self.attribute("display", if stacked { "stacked" } else { "tabs" })
    }

    fn with_translatable(mut self, change: impl FnOnce(&mut TranslatableOptions)) -> Self {
        if let Variant::Translatable(translatable) = &mut self.state.variant {
            change(translatable);
        }

        self
    }
}

impl TranslatableOptions {
    pub(crate) fn inner(&self) -> Option<&FieldState> {
        self.inner.as_deref()
    }

    fn inner_rules(&self, settings: &FormSettings) -> Vec<FieldRule> {
        match &self.inner {
            Some(inner) => inner.field_rules(settings),
            None => Vec::new(),
        }
    }

    pub(crate) fn locales(&self, settings: &FormSettings) -> Vec<String> {
        if !self.locales.is_empty() {
            return self.locales.clone();
        }

        if !settings.translatable_locales().is_empty() {
            return settings.translatable_locales().to_vec();
        }

        vec![settings.locale().to_owned()]
    }

    fn default_locale(&self, locales: &[String], settings: &FormSettings) -> String {
        if let Some(locale) = self
            .default_locale
            .as_ref()
            .filter(|locale| locales.contains(locale))
        {
            return locale.clone();
        }

        let application = settings.locale().to_owned();

        if locales.contains(&application) {
            return application;
        }

        locales.first().cloned().unwrap_or_default()
    }

    pub(crate) fn required_locales(&self, settings: &FormSettings) -> Vec<String> {
        let locales = self.locales(settings);

        if self
            .inner_rules(settings)
            .contains(&FieldRule::from("required"))
        {
            return locales;
        }

        if !self.required {
            return Vec::new();
        }

        let Some(required) = &self.required_locales else {
            return vec![self.default_locale(&locales, settings)];
        };

        locales
            .into_iter()
            .filter(|locale| required.contains(locale))
            .collect()
    }

    pub(crate) fn rules(&self, rules: &[FieldRule]) -> Vec<FieldRule> {
        let presence = if self.required {
            "required"
        } else {
            "nullable"
        };
        let mut combined: Vec<FieldRule> = Vec::new();

        for rule in [FieldRule::from(presence), FieldRule::from("array")]
            .into_iter()
            .chain(rules.iter().cloned())
        {
            if !combined.contains(&rule) {
                combined.push(rule);
            }
        }

        combined
    }

    pub(crate) fn nested_rules(
        &self,
        name: &str,
        settings: &FormSettings,
    ) -> Vec<(String, Vec<FieldRule>)> {
        if name.is_empty() {
            return Vec::new();
        }

        let inner: Vec<FieldRule> = self
            .inner_rules(settings)
            .into_iter()
            .filter(|rule| !matches!(rule.as_named(), Some("required" | "nullable")))
            .collect();
        let required = self.required_locales(settings);

        self.locales(settings)
            .into_iter()
            .map(|locale| {
                let presence = if required.contains(&locale) {
                    "required"
                } else {
                    "nullable"
                };
                let rules = std::iter::once(FieldRule::from(presence))
                    .chain(inner.iter().cloned())
                    .collect();

                (format!("{name}.{locale}"), rules)
            })
            .collect()
    }

    pub(crate) fn attributes(
        &self,
        name: &str,
        label: Option<&str>,
        settings: &FormSettings,
    ) -> Vec<(String, String)> {
        if name.is_empty() {
            return Vec::new();
        }

        let label = label.map_or_else(|| name.replace('_', " "), str::to_owned);
        let template = field_translation(settings.locale(), "translatable-attribute");

        self.locales(settings)
            .into_iter()
            .map(|locale| {
                let attribute = replace_placeholders(
                    &template,
                    &[
                        ("label", &label),
                        ("locale", &self.locale_name(&locale, settings)),
                    ],
                );

                (format!("{name}.{locale}"), attribute)
            })
            .collect()
    }

    fn locale_name(&self, locale: &str, settings: &FormSettings) -> String {
        if let Some((_, label)) = self.locale_labels.iter().find(|(known, _)| known == locale) {
            return label.clone();
        }

        if let Some(name) = settings.translatable_locale_name(locale) {
            return name.to_owned();
        }

        let key = locale.replace('_', "-").to_lowercase();

        if let Some(name) = locale_name_translation(settings.locale(), &key) {
            return name;
        }

        display_language(locale, settings.locale())
    }

    pub(crate) fn normalize(&self, value: Value, settings: &FormSettings) -> Result<Value, String> {
        let translation = |locale: &str| match &value {
            Value::Object(translations) => translations.get(locale).cloned(),
            Value::Array(items) => locale
                .parse::<usize>()
                .ok()
                .filter(|index| index.to_string() == locale)
                .and_then(|index| items.get(index).cloned()),
            _ => None,
        };

        if !value.is_object() && !value.is_array() {
            return Ok(value);
        }

        let mut normalized = Map::new();

        for locale in self.locales(settings) {
            let value = translation(&locale).unwrap_or(Value::Null);
            let value = match &self.inner {
                Some(inner) => inner.normalize_value(value, settings)?,
                None => value,
            };

            normalized.insert(locale, value);
        }

        Ok(Value::Object(normalized))
    }

    pub(crate) fn extend_schema(&self, schema: &mut Map<String, Value>, settings: &FormSettings) {
        let locales = self.locales(settings);
        let default_locale = self.default_locale(&locales, settings);
        let mut field = match &self.inner {
            Some(inner) => inner.schema(settings, &ConditionChain::default()),
            None => crate::Text::make("")
                .state
                .schema(settings, &ConditionChain::default()),
        };

        for key in ["name", "condition", "default"] {
            field.shift_remove(key);
        }

        let options: Vec<Value> = locales
            .iter()
            .map(|locale| {
                let label = self
                    .locale_labels
                    .iter()
                    .find(|(known, _)| known == locale)
                    .map_or_else(|| locale.to_uppercase(), |(_, label)| label.clone());

                json!({ "value": locale, "label": label })
            })
            .collect();

        schema.insert("locales".to_owned(), Value::Array(options));
        schema.insert("defaultLocale".to_owned(), Value::String(default_locale));
        schema.insert(
            "requiredLocales".to_owned(),
            json!(self.required_locales(settings)),
        );
        schema.insert("field".to_owned(), Value::Object(field));
    }
}

fn display_language(locale: &str, application_locale: &str) -> String {
    let language_of = |locale: &str| {
        locale
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_lowercase()
    };
    let language = language_of(locale);
    let application_language = language_of(application_locale);

    if language.is_empty() || !NAME_LANGUAGES.contains(&application_language.as_str()) {
        return locale.to_uppercase();
    }

    if language == "fy" && application_language == "en" {
        return "Western Frisian".to_owned();
    }

    if let Some(name) = locale_name_translation(&application_language, &language) {
        return name;
    }

    if language == locale {
        return locale.to_uppercase();
    }

    let mut characters = language.chars();

    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

fn replace_placeholders(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut replaced = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(position) = rest.find(':') {
        replaced.push_str(&rest[..position]);
        rest = &rest[position..];

        let found = replacements
            .iter()
            .filter(|(key, _)| rest[1..].starts_with(key))
            .max_by_key(|(key, _)| key.len());

        match found {
            Some((key, value)) => {
                replaced.push_str(value);
                rest = &rest[key.len() + 1..];
            }
            None => {
                replaced.push(':');
                rest = &rest[1..];
            }
        }
    }

    replaced.push_str(rest);
    replaced
}
