use serde::{Serialize, Serializer};

use crate::translations::money_translation;

const NO_BREAK_SPACE: char = '\u{a0}';

const FALLBACK_SYMBOLS: [(&str, &str); 4] =
    [("EUR", "€"), ("USD", "$"), ("GBP", "£"), ("JPY", "¥")];

const ENGLISH_SYMBOLS: [(&str, &str); 22] = [
    ("AUD", "A$"),
    ("BRL", "R$"),
    ("CAD", "CA$"),
    ("CNY", "CN¥"),
    ("EUR", "€"),
    ("GBP", "£"),
    ("HKD", "HK$"),
    ("ILS", "₪"),
    ("INR", "₹"),
    ("JPY", "¥"),
    ("KRW", "₩"),
    ("MXN", "MX$"),
    ("NZD", "NZ$"),
    ("PHP", "₱"),
    ("TWD", "NT$"),
    ("USD", "$"),
    ("VND", "₫"),
    ("XAF", "FCFA"),
    ("XCD", "EC$"),
    ("XOF", "F\u{202f}CFA"),
    ("XPF", "CFPF"),
    ("XXX", "¤"),
];

const BRITISH_SYMBOLS: [(&str, &str); 2] = [("JPY", "JP¥"), ("USD", "US$")];

const DUTCH_SYMBOLS: [(&str, &str); 22] = [
    ("AUD", "AU$"),
    ("BRL", "R$"),
    ("CAD", "C$"),
    ("CNY", "CN¥"),
    ("EUR", "€"),
    ("FJD", "FJ$"),
    ("GBP", "£"),
    ("HKD", "HK$"),
    ("ILS", "₪"),
    ("INR", "₹"),
    ("JPY", "JP¥"),
    ("KRW", "₩"),
    ("MXN", "MX$"),
    ("NZD", "NZ$"),
    ("SBD", "SI$"),
    ("THB", "฿"),
    ("TWD", "NT$"),
    ("USD", "US$"),
    ("VND", "₫"),
    ("XAF", "FCFA"),
    ("XCD", "EC$"),
    ("XOF", "F\u{202f}CFA"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyBounds {
    min: Option<i64>,
    max: Option<i64>,
    currency: String,
    decimals: u32,
    locale: Option<String>,
}

#[derive(Clone, Copy)]
enum Style {
    English,
    British,
    Dutch,
}

impl MoneyBounds {
    pub fn new(min: Option<i64>, max: Option<i64>) -> Self {
        Self {
            min,
            max,
            currency: "EUR".to_owned(),
            decimals: 2,
            locale: None,
        }
    }

    #[must_use]
    pub fn currency(mut self, currency: impl Into<String>) -> Self {
        self.currency = currency.into();
        self
    }

    #[must_use]
    pub fn decimals(mut self, decimals: u32) -> Self {
        self.decimals = decimals;
        self
    }

    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into()).filter(|locale| !locale.is_empty());
        self
    }

    pub fn min(&self) -> Option<i64> {
        self.min
    }

    pub fn max(&self) -> Option<i64> {
        self.max
    }

    pub(crate) fn crossed(&self, amount: i64) -> Option<(&'static str, i64)> {
        if let Some(min) = self.min.filter(|min| amount < *min) {
            return Some(("money-min", min));
        }

        self.max
            .filter(|max| amount > *max)
            .map(|max| ("money-max", max))
    }

    pub fn format(&self, minor_units: i64, application_locale: &str) -> String {
        let locale = self.locale.as_deref().unwrap_or(application_locale);
        let negative = minor_units < 0;
        let (whole, fraction) = self.digits(minor_units.unsigned_abs());

        let Some(style) = style_of(locale) else {
            return self.fallback_format(negative, &whole, &fraction, locale);
        };

        let sign = if negative { "-" } else { "" };
        let symbol = style.symbol(&self.currency);

        match style {
            Style::Dutch => format!(
                "{symbol}{NO_BREAK_SPACE}{sign}{}",
                number(&whole, &fraction, '.', ',')
            ),
            Style::English | Style::British => {
                let spacing = if symbol.ends_with(char::is_alphabetic) {
                    NO_BREAK_SPACE.to_string()
                } else {
                    String::new()
                };

                format!(
                    "{sign}{symbol}{spacing}{}",
                    number(&whole, &fraction, ',', '.')
                )
            }
        }
    }

    fn digits(&self, amount: u64) -> (String, String) {
        let digits = format!("{amount:0>width$}", width = self.decimals as usize + 1);
        let (whole, fraction) = digits.split_at(digits.len() - self.decimals as usize);

        (whole.to_owned(), fraction.to_owned())
    }

    fn fallback_format(&self, negative: bool, whole: &str, fraction: &str, locale: &str) -> String {
        let symbol = FALLBACK_SYMBOLS
            .iter()
            .find(|(code, _)| *code == self.currency)
            .map_or(self.currency.as_str(), |(_, symbol)| symbol);
        let comma_decimals = money_translation(locale, "decimal-separator") == ",";
        let sign = if negative { "-" } else { "" };

        if comma_decimals {
            return format!("{symbol} {sign}{}", number(whole, fraction, '.', ','));
        }

        format!("{sign}{symbol}{}", number(whole, fraction, ',', '.'))
    }
}

impl Style {
    fn symbol(self, currency: &str) -> &str {
        let tables: &[&[(&str, &str)]] = match self {
            Self::English => &[&ENGLISH_SYMBOLS],
            Self::British => &[&BRITISH_SYMBOLS, &ENGLISH_SYMBOLS],
            Self::Dutch => &[&DUTCH_SYMBOLS],
        };

        tables
            .iter()
            .find_map(|table| table.iter().find(|(code, _)| *code == currency))
            .map_or(currency, |(_, symbol)| symbol)
    }
}

impl Serialize for MoneyBounds {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let bound = |bound: Option<i64>| bound.map(|bound| bound.to_string()).unwrap_or_default();

        serializer.serialize_str(&format!(
            "money_bounds:{},{}",
            bound(self.min),
            bound(self.max)
        ))
    }
}

fn style_of(locale: &str) -> Option<Style> {
    match locale.replace('_', "-").to_ascii_lowercase().as_str() {
        "en" | "en-us" => Some(Style::English),
        "en-gb" => Some(Style::British),
        "nl" | "nl-nl" | "nl-be" => Some(Style::Dutch),
        _ => None,
    }
}

fn number(whole: &str, fraction: &str, thousands: char, decimal: char) -> String {
    let mut grouped = String::new();

    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(thousands);
        }

        grouped.push(digit);
    }

    if fraction.is_empty() {
        return grouped;
    }

    format!("{grouped}{decimal}{fraction}")
}

#[cfg(test)]
mod tests {
    use super::MoneyBounds;

    fn formatted(bounds: MoneyBounds, minor_units: i64, locale: &str) -> String {
        bounds.format(minor_units, locale)
    }

    #[test]
    fn it_formats_amounts_like_icu() {
        let euro = MoneyBounds::new(None, None);

        assert_eq!(formatted(euro.clone(), -123456750, "en"), "-€1,234,567.50");
        assert_eq!(
            formatted(euro.clone(), -123456750, "nl"),
            "€\u{a0}-1.234.567,50"
        );
        assert_eq!(formatted(euro, 50, "nl_BE"), "€\u{a0}0,50");

        let yen = MoneyBounds::new(None, None).currency("JPY").decimals(0);

        assert_eq!(formatted(yen.clone(), -1234568, "en-US"), "-¥1,234,568");
        assert_eq!(formatted(yen.clone(), 0, "en_GB"), "JP¥0");
        assert_eq!(formatted(yen, 5, "nl"), "JP¥\u{a0}5");

        let dinar = MoneyBounds::new(None, None).currency("KWD").decimals(3);

        assert_eq!(
            formatted(dinar.clone(), -1234567500, "en"),
            "-KWD\u{a0}1,234,567.500"
        );
        assert_eq!(formatted(dinar, 500, "nl"), "KWD\u{a0}0,500");
        assert_eq!(
            formatted(MoneyBounds::new(None, None).currency("XOF"), -123400, "en"),
            "-F\u{202f}CFA\u{a0}1,234.00"
        );
    }

    #[test]
    fn it_formats_other_locales_like_php_without_intl() {
        let euro = MoneyBounds::new(None, None).locale("de");

        assert_eq!(formatted(euro.clone(), -123456, "nl"), "-€1,234.56");
        assert_eq!(
            formatted(MoneyBounds::new(None, None).currency("CHF"), 5, "fr"),
            "CHF0.05"
        );
    }
}
