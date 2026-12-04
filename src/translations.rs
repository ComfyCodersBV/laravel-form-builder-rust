use serde_json::Value;

const FALLBACK_LOCALE: &str = "en";

const BUTTONS: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/buttons.json")),
    ("nl", include_str!("../resources/lang/nl/buttons.json")),
];

const FIELDS: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/fields.json")),
    ("nl", include_str!("../resources/lang/nl/fields.json")),
];

const LOCALES: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/locales.json")),
    ("nl", include_str!("../resources/lang/nl/locales.json")),
];

const MONEY: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/money.json")),
    ("nl", include_str!("../resources/lang/nl/money.json")),
];

const RECAPTCHA: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/recaptcha.json")),
    ("nl", include_str!("../resources/lang/nl/recaptcha.json")),
];

const VALIDATION: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/validation.json")),
    ("nl", include_str!("../resources/lang/nl/validation.json")),
];

pub(crate) fn button_translation(locale: &str, key: &str) -> String {
    translation(&BUTTONS, "buttons", locale, key)
}

pub(crate) fn field_translation(locale: &str, key: &str) -> String {
    translation(&FIELDS, "fields", locale, key)
}

pub(crate) fn locale_name_translation(locale: &str, key: &str) -> Option<String> {
    lookup(&LOCALES, locale, key).or_else(|| lookup(&LOCALES, FALLBACK_LOCALE, key))
}

pub(crate) fn money_translation(locale: &str, key: &str) -> String {
    translation(&MONEY, "money", locale, key)
}

pub(crate) fn recaptcha_translation(locale: &str, key: &str) -> String {
    translation(&RECAPTCHA, "recaptcha", locale, key)
}

pub(crate) fn validation_translation(locale: &str, key: &str) -> String {
    translation(&VALIDATION, "validation", locale, key)
}

fn translation(files: &[(&str, &str)], group: &str, locale: &str, key: &str) -> String {
    lookup(files, locale, key)
        .or_else(|| lookup(files, FALLBACK_LOCALE, key))
        .unwrap_or_else(|| format!("form-builder::{group}.{key}"))
}

fn lookup(files: &[(&str, &str)], locale: &str, key: &str) -> Option<String> {
    let (_, contents) = files.iter().find(|(known, _)| *known == locale)?;
    let translations: Value = serde_json::from_str(contents).ok()?;

    translations[key].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{field_translation, validation_translation};

    #[test]
    fn it_falls_back_to_english_and_then_to_the_key() {
        assert_eq!(field_translation("nl", "increment"), "Verhogen");
        assert_eq!(field_translation("de", "increment"), "Increase");
        assert_eq!(
            field_translation("nl", "missing"),
            "form-builder::fields.missing"
        );
        assert_eq!(
            validation_translation("de", "date-unavailable"),
            "The :attribute cannot be on that date."
        );
    }
}
