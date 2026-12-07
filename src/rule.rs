use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::charset::Charset;
use crate::date::{AvailableDate, DateBounds};
use crate::money::MoneyBounds;
use crate::option::{DependentOption, DisabledOption};

const PRESENCE_RULES: [&str; 4] = ["filled", "nullable", "required", "sometimes"];

const CONDITIONAL_REQUIRED_RULES: [&str; 8] = [
    "required_if",
    "required_if_accepted",
    "required_if_declined",
    "required_unless",
    "required_with",
    "required_with_all",
    "required_without",
    "required_without_all",
];

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldRule {
    Named(String),
    AvailableDate(AvailableDate),
    DateBounds(DateBounds),
    DependentOption(DependentOption),
    DisabledOption(DisabledOption),
    MoneyBounds(MoneyBounds),
    In(Vec<String>),
    Charset(Charset),
}

impl FieldRule {
    pub fn as_named(&self) -> Option<&str> {
        match self {
            Self::Named(rule) => Some(rule),
            _ => None,
        }
    }

    pub(crate) fn exclude_unless(field: &str, values: &[String]) -> Self {
        let parameters: Vec<String> = std::iter::once(field)
            .chain(values.iter().map(String::as_str))
            .map(rule_parameter)
            .collect();

        Self::Named(format!("exclude_unless:{}", parameters.join(",")))
    }

    pub(crate) fn with_parameters(name: &str, parameters: &[String]) -> Self {
        let parameters: Vec<String> = parameters
            .iter()
            .map(|parameter| rule_parameter(parameter))
            .collect();

        Self::Named(format!("{name}:{}", parameters.join(",")))
    }

    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Named(rule) => rule.split_once(':').map_or(rule.as_str(), |(name, _)| name),
            Self::AvailableDate(_) => "available_date",
            Self::DateBounds(_) => "date_bounds",
            Self::DependentOption(_) => "dependent_option",
            Self::DisabledOption(_) => "disabled_option",
            Self::MoneyBounds(_) => "money_bounds",
            Self::In(_) => "in",
            Self::Charset(_) => "charset",
        }
    }

    pub(crate) fn parameters(&self) -> Vec<String> {
        if let Self::In(values) = self {
            return values.clone();
        }

        match self.as_named().and_then(|rule| rule.split_once(':')) {
            Some(("regex" | "not_regex", pattern)) => vec![pattern.to_owned()],
            Some((_, parameters)) => csv_parameters(parameters),
            None => Vec::new(),
        }
    }

    fn is_leading(&self) -> bool {
        self.as_named()
            .is_some_and(|rule| rule == "bail" || rule == "exclude" || rule.starts_with("exclude_"))
    }

    fn is_presence(&self) -> bool {
        self.as_named().is_some_and(|rule| {
            let name = rule.split_once(':').map_or(rule, |(name, _)| name);

            PRESENCE_RULES.contains(&rule) || CONDITIONAL_REQUIRED_RULES.contains(&name)
        })
    }
}

impl Serialize for FieldRule {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Named(rule) => serializer.serialize_str(rule),
            Self::DependentOption(rule) => rule.serialize(serializer),
            Self::DisabledOption(rule) => rule.serialize(serializer),
            Self::MoneyBounds(rule) => rule.serialize(serializer),
            Self::Charset(rule) => rule.serialize(serializer),
            Self::In(_) => serializer.serialize_map(Some(0))?.end(),
            _ => serializer.serialize_str(self.name()),
        }
    }
}

impl From<AvailableDate> for FieldRule {
    fn from(rule: AvailableDate) -> Self {
        Self::AvailableDate(rule)
    }
}

impl From<DateBounds> for FieldRule {
    fn from(rule: DateBounds) -> Self {
        Self::DateBounds(rule)
    }
}

impl From<DependentOption> for FieldRule {
    fn from(rule: DependentOption) -> Self {
        Self::DependentOption(rule)
    }
}

impl From<DisabledOption> for FieldRule {
    fn from(rule: DisabledOption) -> Self {
        Self::DisabledOption(rule)
    }
}

impl From<MoneyBounds> for FieldRule {
    fn from(rule: MoneyBounds) -> Self {
        Self::MoneyBounds(rule)
    }
}

impl From<Charset> for FieldRule {
    fn from(rule: Charset) -> Self {
        Self::Charset(rule)
    }
}

impl From<&str> for FieldRule {
    fn from(rule: &str) -> Self {
        Self::Named(rule.to_owned())
    }
}

impl From<String> for FieldRule {
    fn from(rule: String) -> Self {
        Self::Named(rule)
    }
}

fn rule_parameter(parameter: &str) -> String {
    if !parameter.contains(',') && !parameter.contains('"') {
        return parameter.to_owned();
    }

    format!("\"{}\"", parameter.replace('"', "\"\""))
}

fn csv_parameters(text: &str) -> Vec<String> {
    let mut parameters = Vec::new();
    let mut current = String::new();
    let mut characters = text.chars().peekable();
    let mut quoted = false;
    let mut at_start = true;

    while let Some(character) = characters.next() {
        if quoted {
            match character {
                '"' if characters.peek() == Some(&'"') => {
                    current.push('"');
                    characters.next();
                }
                '"' => quoted = false,
                other => current.push(other),
            }
            continue;
        }

        match character {
            '"' if at_start => {
                quoted = true;
                at_start = false;
            }
            ',' => {
                parameters.push(std::mem::take(&mut current));
                at_start = true;
            }
            other => {
                current.push(other);
                at_start = false;
            }
        }
    }

    parameters.push(current);
    parameters
}

pub(crate) fn presence_first(rules: &[FieldRule]) -> Vec<&FieldRule> {
    let leading = rules.iter().filter(|rule| rule.is_leading());
    let presence = rules
        .iter()
        .filter(|rule| !rule.is_leading() && rule.is_presence());
    let rest = rules
        .iter()
        .filter(|rule| !rule.is_leading() && !rule.is_presence());

    leading.chain(presence).chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::{FieldRule, presence_first};

    #[test]
    fn it_reads_rule_parameters_back_like_str_getcsv() {
        let values = vec!["Paris, France".to_owned(), "say \"hi\"".to_owned()];
        let rule = FieldRule::exclude_unless("city", &values);

        assert_eq!(rule.name(), "exclude_unless");
        assert_eq!(rule.parameters(), ["city", "Paris, France", "say \"hi\""]);
        assert_eq!(FieldRule::from("in:a,,b").parameters(), ["a", "", "b"]);
        assert!(FieldRule::from("required").parameters().is_empty());
    }

    #[test]
    fn it_quotes_exclusion_parameters_like_php() {
        let values = vec![
            "Paris, France".to_owned(),
            "say \"hi\"".to_owned(),
            "x".to_owned(),
        ];
        let rule = FieldRule::exclude_unless("city", &values);

        assert_eq!(
            rule.as_named(),
            Some("exclude_unless:city,\"Paris, France\",\"say \"\"hi\"\"\",x")
        );
    }

    fn ordered(rules: &[&str]) -> Vec<String> {
        let rules: Vec<FieldRule> = rules.iter().copied().map(FieldRule::from).collect();

        presence_first(&rules)
            .into_iter()
            .filter_map(FieldRule::as_named)
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn it_puts_exclusions_and_bail_first_then_presence_rules() {
        assert_eq!(
            ordered(&[
                "string",
                "required_if:kind,other",
                "exclude_unless:kind,other",
                "bail",
                "nullable",
                "required_array_keys:a",
            ]),
            [
                "exclude_unless:kind,other",
                "bail",
                "required_if:kind,other",
                "nullable",
                "string",
                "required_array_keys:a",
            ]
        );
    }
}
