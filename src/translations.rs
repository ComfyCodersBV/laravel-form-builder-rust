use serde_json::Value;

const FALLBACK_LOCALE: &str = "en";

const FIELDS: [(&str, &str); 2] = [
    ("en", include_str!("../resources/lang/en/fields.json")),
    ("nl", include_str!("../resources/lang/nl/fields.json")),
];

pub(crate) fn field_translation(locale: &str, key: &str) -> String {
    lookup(locale, key)
        .or_else(|| lookup(FALLBACK_LOCALE, key))
        .unwrap_or_else(|| format!("form-builder::fields.{key}"))
}

fn lookup(locale: &str, key: &str) -> Option<String> {
    let (_, contents) = FIELDS.iter().find(|(known, _)| *known == locale)?;
    let translations: Value = serde_json::from_str(contents).ok()?;

    translations[key].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::field_translation;

    #[test]
    fn it_falls_back_to_english_and_then_to_the_key() {
        assert_eq!(field_translation("nl", "increment"), "Verhogen");
        assert_eq!(field_translation("de", "increment"), "Increase");
        assert_eq!(
            field_translation("nl", "missing"),
            "form-builder::fields.missing"
        );
    }
}
