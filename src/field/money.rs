use serde_json::{Map, Value};

use super::{Field, NumberValue, Variant, kind};
use crate::money::MoneyBounds;
use crate::php::numeric_string;
use crate::provider::FormSettings;
use crate::rule::FieldRule;

const MAX_DECIMALS: u32 = 4;
const LOWEST_WHOLE_FLOAT: f64 = -9_223_372_036_854_775_808.0;
const PAST_HIGHEST_WHOLE_FLOAT: f64 = 9_223_372_036_854_775_808.0;
const MICRO_UNITS_PER_UNIT: f64 = 1_000_000.0;
const LARGEST_EXACT_FLOAT_INTEGER: f64 = 9_007_199_254_740_992.0;

const ZERO_DECIMAL_CURRENCIES: [&str; 17] = [
    "BIF", "CLP", "DJF", "GNF", "ISK", "JPY", "KMF", "KRW", "PYG", "RWF", "UGX", "UYI", "VND",
    "VUV", "XAF", "XOF", "XPF",
];

const THREE_DECIMAL_CURRENCIES: [&str; 7] = ["BHD", "IQD", "JOD", "KWD", "LYD", "OMR", "TND"];

#[derive(Debug, Clone, Default)]
pub(crate) struct MoneyOptions {
    currency: Option<String>,
    locale: Option<String>,
    decimals: Option<u32>,
    min: Option<f64>,
    max: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
enum Bound {
    Minimum,
    Maximum,
}

impl Field<kind::Money> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("money", name);
        field.state.variant = Variant::Money(MoneyOptions::default());
        field
    }

    pub fn currency(self, currency: impl AsRef<str>) -> Self {
        let currency = currency.as_ref().to_ascii_uppercase();

        self.with_money(|money| money.currency = Some(currency))
    }

    pub fn locale(self, locale: impl Into<String>) -> Self {
        let locale = locale.into();

        self.with_money(|money| money.locale = Some(locale))
    }

    pub fn decimals(self, decimals: u32) -> Self {
        self.with_money(|money| money.decimals = Some(decimals.min(MAX_DECIMALS)))
    }

    pub fn min_value(self, amount: impl Into<NumberValue>) -> Self {
        let amount = amount.into();

        self.with_money(|money| money.min = Some(major_units(amount)))
    }

    pub fn max_value(self, amount: impl Into<NumberValue>) -> Self {
        let amount = amount.into();

        self.with_money(|money| money.max = Some(major_units(amount)))
    }

    pub fn unsigned(self) -> Self {
        self.min_value(0)
    }

    fn with_money(mut self, change: impl FnOnce(&mut MoneyOptions)) -> Self {
        if let Variant::Money(money) = &mut self.state.variant {
            change(money);
        }

        self
    }
}

impl MoneyOptions {
    fn known_decimals(&self) -> Option<u32> {
        if self.decimals.is_some() {
            return self.decimals;
        }

        self.currency.as_deref().map(currency_decimals)
    }

    pub(crate) fn currency_code(&self, settings: &FormSettings) -> String {
        self.currency
            .clone()
            .unwrap_or_else(|| settings.money_currency().to_owned())
    }

    pub(crate) fn decimals(&self, settings: &FormSettings) -> u32 {
        self.known_decimals()
            .unwrap_or_else(|| currency_decimals(settings.money_currency()))
    }

    fn bound_in_minor_units(
        &self,
        bound: Bound,
        settings: &FormSettings,
    ) -> Result<Option<i64>, String> {
        let amount = match bound {
            Bound::Minimum => self.min,
            Bound::Maximum => self.max,
        };
        let Some(amount) = amount else {
            return Ok(None);
        };

        let scaled = amount * 10f64.powi(self.decimals(settings) as i32);
        let micro_units = scaled * MICRO_UNITS_PER_UNIT;
        let exact = if micro_units.abs() < LARGEST_EXACT_FLOAT_INTEGER {
            micro_units.round() / MICRO_UNITS_PER_UNIT
        } else {
            scaled
        };
        let inwards = match bound {
            Bound::Minimum => exact.ceil(),
            Bound::Maximum => exact.floor(),
        };

        whole_number(inwards).map(Some)
    }

    fn minor_units(&self, bound: Bound, settings: &FormSettings) -> Option<i64> {
        self.bound_in_minor_units(bound, settings).ok().flatten()
    }

    pub(crate) fn problem(&self, name: &str, settings: &FormSettings) -> Option<String> {
        [("minimum", Bound::Minimum), ("maximum", Bound::Maximum)]
            .into_iter()
            .find_map(|(label, bound)| {
                self.bound_in_minor_units(bound, settings)
                    .err()
                    .map(|problem| format!("the {label} of money field \"{name}\": {problem}"))
            })
    }

    pub(crate) fn rules(&self, rules: &[FieldRule], settings: &FormSettings) -> Vec<FieldRule> {
        let required = rules.iter().any(|rule| rule.as_named() == Some("required"));
        let presence = (!required).then(|| FieldRule::from("nullable"));
        let mut combined: Vec<FieldRule> = Vec::new();

        for rule in presence
            .into_iter()
            .chain(rules.iter().cloned())
            .chain(std::iter::once(FieldRule::from("integer")))
        {
            if !combined.contains(&rule) {
                combined.push(rule);
            }
        }

        combined.extend(self.bounds_rule(settings).map(FieldRule::from));
        combined
    }

    pub(crate) fn bounds_rule(&self, settings: &FormSettings) -> Option<MoneyBounds> {
        let min = self.minor_units(Bound::Minimum, settings);
        let max = self.minor_units(Bound::Maximum, settings);

        if min.is_none() && max.is_none() {
            return None;
        }

        let bounds = MoneyBounds::new(min, max)
            .currency(self.currency_code(settings))
            .decimals(self.decimals(settings));

        Some(match &self.locale {
            Some(locale) => bounds.locale(locale.clone()),
            None => bounds,
        })
    }

    pub(crate) fn extend_schema(&self, schema: &mut Map<String, Value>, settings: &FormSettings) {
        schema.insert(
            "currency".to_owned(),
            Value::String(self.currency_code(settings)),
        );
        schema.insert("decimals".to_owned(), self.decimals(settings).into());

        if let Some(locale) = &self.locale {
            schema.insert("locale".to_owned(), Value::String(locale.clone()));
        }

        for (key, bound) in [("min", Bound::Minimum), ("max", Bound::Maximum)] {
            if let Some(minor_units) = self.minor_units(bound, settings) {
                schema.insert(key.to_owned(), minor_units.into());
            }
        }
    }
}

pub(crate) fn normalize_money(value: Value) -> Result<Value, String> {
    match value {
        Value::String(text) if text.is_empty() => Ok(Value::Null),
        Value::Number(number) if number.is_f64() => match number.as_f64() {
            Some(float) => whole_number(float).map(Value::from),
            None => Ok(Value::Number(number)),
        },
        Value::String(text) => match numeric_string(&text) {
            Some(number) => whole_number(number).map(Value::from),
            None => Ok(Value::String(text)),
        },
        other => Ok(other),
    }
}

fn major_units(amount: NumberValue) -> f64 {
    match amount {
        NumberValue::Integer(integer) => integer as f64,
        NumberValue::Float(float) => float,
    }
}

fn whole_number(float: f64) -> Result<i64, String> {
    let rounded = float.round();

    if !rounded.is_finite() || rounded < LOWEST_WHOLE_FLOAT || rounded >= PAST_HIGHEST_WHOLE_FLOAT {
        return Err(format!(
            "the amount {float} is not representable as a whole number of minor units"
        ));
    }

    Ok(rounded as i64)
}

fn currency_decimals(currency: &str) -> u32 {
    if ZERO_DECIMAL_CURRENCIES.contains(&currency) {
        return 0;
    }

    if THREE_DECIMAL_CURRENCIES.contains(&currency) {
        return 3;
    }

    2
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::normalize_money;

    #[test]
    fn it_rounds_amounts_to_whole_minor_units_as_php_does() {
        assert_eq!(normalize_money(json!("1250")), Ok(json!(1250)));
        assert_eq!(normalize_money(json!("-0")), Ok(json!(0)));
        assert_eq!(normalize_money(json!("12\n")), Ok(json!(12)));
        assert_eq!(normalize_money(json!(12.5)), Ok(json!(13)));
        assert_eq!(
            normalize_money(json!(9.2e18)),
            Ok(json!(9_200_000_000_000_000_000_i64))
        );
        assert_eq!(
            normalize_money(json!("9007199254740993")),
            Ok(json!(9_007_199_254_740_992_i64))
        );
        assert_eq!(normalize_money(json!("")), Ok(Value::Null));
        assert_eq!(normalize_money(json!(true)), Ok(json!(true)));
    }

    #[test]
    fn it_refuses_amounts_php_cannot_cast_to_an_integer() {
        for amount in [json!(9.3e18), json!(-1e20), json!("1e400"), json!("-1e400")] {
            assert!(
                normalize_money(amount.clone()).is_err(),
                "{amount} should be refused"
            );
        }
    }
}
