use laravel::validation::{Number, Rule, Rules};

use super::types::{Boolean, Integer, List, Numeric, TextSize};
use crate::rule::FieldRule;
use crate::{Error, Result};

const NUMERIC_RULES: [&str; 3] = ["decimal", "integer", "numeric"];
const ARRAY_RULES: [&str; 2] = ["array", "list"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SizeContext {
    Text,
    Numeric,
    Array,
}

pub(crate) fn validator(
    rules: &[(String, Vec<FieldRule>)],
    attributes: &[(String, String)],
) -> Result<Rules> {
    let mut validator = Rules::new();

    for (name, field_rules) in rules {
        let context = size_context(field_rules);
        let mut translated = Vec::new();

        for rule in field_rules {
            match rule.name() {
                "nullable" => validator = validator.nullable(name.as_str()),
                "sometimes" => validator = validator.sometimes(name.as_str()),
                _ => translated.push(translate(rule, context).map_err(|problem| {
                    Error::Definition(format!(
                        "the rule \"{}\" on field \"{name}\" {problem}",
                        rule.as_named().unwrap_or_default()
                    ))
                })?),
            }
        }

        validator = validator.field(name.as_str(), translated);
    }

    for (name, label) in attributes {
        validator = validator.label(name.as_str(), label.as_str());
    }

    Ok(validator)
}

fn size_context(rules: &[FieldRule]) -> SizeContext {
    if rules
        .iter()
        .any(|rule| NUMERIC_RULES.contains(&rule.name()))
    {
        return SizeContext::Numeric;
    }

    if rules.iter().any(|rule| ARRAY_RULES.contains(&rule.name())) {
        return SizeContext::Array;
    }

    SizeContext::Text
}

fn translate(rule: &FieldRule, context: SizeContext) -> std::result::Result<Rule, String> {
    let parameters = rule.parameters();

    let translated = match rule.name() {
        "accepted" => Rule::accepted(),
        "alpha" => Rule::alpha(),
        "alpha_dash" => Rule::alpha_dash(),
        "alpha_num" => Rule::alpha_num(),
        "array" => Rule::custom(List),
        "ascii" => Rule::ascii(),
        "bail" => Rule::bail(),
        "between" if context == SizeContext::Numeric => {
            let [min, max] = numbers::<2>(&parameters)?;
            Rule::between(min, max)
        }
        "boolean" => Rule::custom(Boolean),
        "confirmed" => Rule::confirmed(),
        "date" => Rule::date(),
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
        "max" => match context {
            SizeContext::Numeric => Rule::max_value(number(&parameters)?),
            SizeContext::Array => Rule::max_items(count(&parameters)?),
            SizeContext::Text => Rule::custom(TextSize::Max(count(&parameters)?)),
        },
        "max_digits" => Rule::max_digits(count(&parameters)?),
        "min" => match context {
            SizeContext::Numeric => Rule::min_value(number(&parameters)?),
            SizeContext::Array => Rule::min_items(count(&parameters)?),
            SizeContext::Text => Rule::custom(TextSize::Min(count(&parameters)?)),
        },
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
    let [number] = numbers::<1>(parameters)?;

    Ok(number)
}

fn numbers<const N: usize>(parameters: &[String]) -> std::result::Result<[Number; N], String> {
    let numbers: Vec<Number> = parameters
        .iter()
        .map(|parameter| parse_number(parameter.trim()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "needs numbers".to_owned())?;

    numbers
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
