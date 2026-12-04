use laravel::validation::{Number, Rule, Rules};
use serde_json::{Map, Value};

use laravel::time::tz::TimeZone;

use super::dates::{Availability, Bounds, Comparison, DateComparison, DateFormat};
use super::money::MoneyRange;
use super::options::{Dependent, Disabled};
use super::types::{Boolean, Integer, Limit, List, Numeric, Size, SizeType};
use crate::data;
use crate::moment::{check_format, timezone};
use crate::php::numeric_string;
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::translations::validation_translation;
use crate::{Error, Result};

struct Context<'a> {
    size: SizeType,
    format: Option<String>,
    rules: &'a [(String, Vec<FieldRule>)],
    timezone: &'a std::result::Result<TimeZone, String>,
    settings: &'a FormSettings,
}

const NUMERIC_RULES: [&str; 3] = ["decimal", "integer", "numeric"];
const ARRAY_RULES: [&str; 2] = ["array", "list"];

pub(crate) fn validator(
    rules: &[(String, Vec<FieldRule>)],
    attributes: &[(String, String)],
    input: &Map<String, Value>,
    settings: &FormSettings,
) -> Result<Rules> {
    let mut validator = Rules::new();
    let application_timezone = timezone(settings.timezone());

    for (name, field_rules) in rules {
        let context = Context {
            size: size_context(field_rules),
            format: date_format(field_rules),
            rules,
            timezone: &application_timezone,
            settings,
        };
        let mut translated = Vec::new();

        let entries_of = entries_of(name);

        for rule in field_rules {
            match (rule.name(), entries_of) {
                ("nullable", Some(list)) => validator = validator.nullable_items(list),
                ("nullable", None) => validator = validator.nullable(name.as_str()),
                ("sometimes", Some(_)) => {}
                ("sometimes", None) => validator = validator.sometimes(name.as_str()),
                _ => translated.push(translate(rule, &context).map_err(|problem| {
                    Error::Definition(format!(
                        "the rule \"{}\" on field \"{name}\" {problem}",
                        rule.as_named().unwrap_or(rule.name())
                    ))
                })?),
            }
        }

        validator = match entries_of {
            Some(list) if data::get(input, list).is_some_and(Value::is_object) => {
                validator.keyed(list).each_value(list, translated)
            }
            Some(list) => validator.each_value(list, translated),
            None => validator.field(name.as_str(), translated),
        };
    }

    for (name, label) in attributes {
        validator = match entries_of(name) {
            Some(_) if !rules.iter().any(|(kept, _)| kept == name) => validator,
            Some(list) => validator.item_label(list, label.as_str()),
            None => validator.label(name.as_str(), label.as_str()),
        };
    }

    Ok(validator)
}

pub(crate) fn entries_of(name: &str) -> Option<&str> {
    name.strip_suffix(".*").filter(|list| !list.contains('*'))
}

fn size_context(rules: &[FieldRule]) -> SizeType {
    if rules
        .iter()
        .any(|rule| NUMERIC_RULES.contains(&rule.name()))
    {
        return SizeType::Numeric;
    }

    if rules.iter().any(|rule| ARRAY_RULES.contains(&rule.name())) {
        return SizeType::Array;
    }

    SizeType::Text
}

fn date_format(rules: &[FieldRule]) -> Option<String> {
    rules
        .iter()
        .find(|rule| rule.name() == "date_format")
        .and_then(|rule| rule.parameters().into_iter().next())
}

fn translate(rule: &FieldRule, context: &Context<'_>) -> std::result::Result<Rule, String> {
    match rule {
        FieldRule::AvailableDate(available) => {
            return Ok(Rule::custom(Availability {
                rule: available.clone(),
                message: validation_translation(context.settings.locale(), "date-unavailable"),
            }));
        }
        FieldRule::DateBounds(bounds) => {
            let locale = context.settings.locale();

            return Ok(Rule::custom(Bounds {
                rule: bounds.clone(),
                timezone: timezone(bounds.resolved_timezone(context.settings.timezone()))?,
                min_message: validation_translation(locale, "date-min"),
                max_message: validation_translation(locale, "date-max"),
            }));
        }
        FieldRule::DependentOption(rule) => return Ok(Rule::custom(Dependent(rule.clone()))),
        FieldRule::DisabledOption(rule) => return Ok(Rule::custom(Disabled(rule.clone()))),
        FieldRule::MoneyBounds(bounds) => {
            return Ok(Rule::custom(MoneyRange {
                rule: bounds.clone(),
                locale: context.settings.locale().to_owned(),
            }));
        }
        FieldRule::Named(_) => {}
    }

    let parameters = rule.parameters();

    if let Some(comparison) = Comparison::of(rule.name()) {
        let other = field(&parameters)
            .map_err(|_| "needs a date or the name of one other field".to_owned())?;

        return Ok(Rule::custom(DateComparison {
            comparison,
            other_format: context
                .rules
                .iter()
                .find(|(name, _)| *name == other)
                .and_then(|(_, rules)| date_format(rules)),
            other,
            format: context.format.clone(),
            timezone: context.timezone.clone()?,
        }));
    }

    let size = context.size;

    let translated = match rule.name() {
        "accepted" => Rule::accepted(),
        "alpha" => Rule::alpha(),
        "alpha_dash" => Rule::alpha_dash(),
        "alpha_num" => Rule::alpha_num(),
        "array" => Rule::custom(List),
        "ascii" => Rule::ascii(),
        "bail" => Rule::bail(),
        "between" => {
            let [min, max] = limits::<2>(&parameters)?;
            Rule::custom(Size::Between(size, min, max))
        }
        "boolean" => Rule::custom(Boolean),
        "confirmed" => Rule::confirmed(),
        "date" => Rule::date(),
        "date_format" => {
            if parameters.is_empty() {
                return Err("needs a date format".to_owned());
            }

            for format in &parameters {
                check_format(format)?;
            }

            Rule::custom(DateFormat {
                formats: parameters,
            })
        }
        "decimal" => match counts(&parameters)?.as_slice() {
            [places] => Rule::decimal(*places),
            [min, max] => Rule::decimal_between(*min, *max),
            _ => return Err("needs one or two numbers of decimal places".to_owned()),
        },
        "declined" => Rule::declined(),
        "different" => Rule::different(field(&parameters)?),
        "digits" => Rule::digits(count(&parameters)?),
        "digits_between" => {
            let [min, max] = counts_of::<2>(&parameters)?;
            Rule::digits_between(min, max)
        }
        "distinct" => Rule::distinct(),
        "doesnt_end_with" => Rule::doesnt_end_with(parameters),
        "doesnt_start_with" => Rule::doesnt_start_with(parameters),
        "email" => Rule::email(),
        "ends_with" => Rule::ends_with(parameters),
        "filled" => Rule::filled(),
        "gt" => Rule::gt(field(&parameters)?),
        "gte" => Rule::gte(field(&parameters)?),
        "hex_color" => Rule::hex_color(),
        "in" => Rule::one_of(parameters),
        "integer" => Rule::custom(Integer),
        "ip" => Rule::ip(),
        "ipv4" => Rule::ipv4(),
        "ipv6" => Rule::ipv6(),
        "json" => Rule::json(),
        "list" => Rule::list(),
        "lowercase" => Rule::lowercase(),
        "lt" => Rule::lt(field(&parameters)?),
        "lte" => Rule::lte(field(&parameters)?),
        "mac_address" => Rule::mac_address(),
        "max" => {
            let [max] = limits::<1>(&parameters)?;
            Rule::custom(Size::Max(size, max))
        }
        "max_digits" => Rule::max_digits(count(&parameters)?),
        "min" => {
            let [min] = limits::<1>(&parameters)?;
            Rule::custom(Size::Min(size, min))
        }
        "min_digits" => Rule::min_digits(count(&parameters)?),
        "missing" => Rule::missing(),
        "multiple_of" => Rule::multiple_of(number(&parameters)?),
        "not_in" => Rule::not_one_of(parameters),
        "numeric" => Rule::custom(Numeric),
        "present" => Rule::present(),
        "prohibited" => Rule::prohibited(),
        "required" => Rule::required(),
        "required_with" => Rule::required_with(fields(parameters)?),
        "required_with_all" => Rule::required_with_all(fields(parameters)?),
        "required_without" => Rule::required_without(fields(parameters)?),
        "required_without_all" => Rule::required_without_all(fields(parameters)?),
        "same" => Rule::same(field(&parameters)?),
        "starts_with" => Rule::starts_with(parameters),
        "string" => Rule::string(),
        "timezone" => Rule::timezone(),
        "ulid" => Rule::ulid(),
        "uppercase" => Rule::uppercase(),
        "uuid" => Rule::uuid(None),
        _ => return Err("has no Laravel Rust counterpart yet".to_owned()),
    };

    Ok(translated)
}

fn field(parameters: &[String]) -> std::result::Result<String, String> {
    match parameters {
        [field] if !field.is_empty() => Ok(field.clone()),
        _ => Err("needs the name of one other field".to_owned()),
    }
}

fn fields(parameters: Vec<String>) -> std::result::Result<Vec<String>, String> {
    if parameters.is_empty() || parameters.iter().any(String::is_empty) {
        return Err("needs the names of other fields".to_owned());
    }

    Ok(parameters)
}

fn count(parameters: &[String]) -> std::result::Result<usize, String> {
    let [count] = counts_of::<1>(parameters)?;

    Ok(count)
}

fn counts(parameters: &[String]) -> std::result::Result<Vec<usize>, String> {
    parameters
        .iter()
        .map(|parameter| parameter.trim().parse::<usize>())
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| "needs whole numbers".to_owned())
}

fn counts_of<const N: usize>(parameters: &[String]) -> std::result::Result<[usize; N], String> {
    counts(parameters)?
        .try_into()
        .map_err(|_| format!("needs {N} whole number(s)"))
}

fn number(parameters: &[String]) -> std::result::Result<Number, String> {
    match parameters {
        [parameter] => parse_number(parameter.trim()).ok_or_else(|| "needs a number".to_owned()),
        _ => Err("needs one number".to_owned()),
    }
}

fn limits<const N: usize>(parameters: &[String]) -> std::result::Result<[Limit; N], String> {
    let limits: Vec<Limit> = parameters
        .iter()
        .map(|parameter| {
            numeric_string(parameter).map(|value| Limit {
                value,
                text: parameter.clone(),
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "needs numbers".to_owned())?;

    limits
        .try_into()
        .map_err(|_| format!("needs {N} number(s)"))
}

fn parse_number(text: &str) -> Option<Number> {
    if let Ok(integer) = text.parse::<i64>() {
        return Some(Number::from(integer));
    }

    text.parse::<f64>()
        .ok()
        .filter(|float| float.is_finite())
        .map(Number::from)
}
