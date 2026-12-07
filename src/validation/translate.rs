use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use laravel::validation::{Number, Rule, Rules};
use serde_json::{Map, Value};

use laravel::time::tz::TimeZone;

use super::charset::CharsetRule;
use super::conditional::{Condition, Dependency};
use super::dates::{Availability, Bounds, CalendarDate, Comparison, DateComparison, DateFormat};
use super::files::{FileCheck, UploadRule};
use super::money::MoneyRange;
use super::options::{Choices, Dependent, Disabled};
use super::pcre::{Matching, pattern_rule};
use super::recaptcha::{Recaptcha, RecaptchaMessages};
use super::types::{Boolean, Integer, Limit, List, Numeric, Size, SizeRule, SizeType};
use super::url::url_rule;
use crate::data;
use crate::moment::{check_format, timezone};
use crate::naming::snake_case;
use crate::php::{numeric_string, php_float_cast};
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::translations::{recaptcha_translation, validation_translation};
use crate::upload::Uploads;
use crate::{Error, Result};

struct Context<'a> {
    size: SizeType,
    has_array_rule: bool,
    format: Option<String>,
    rules: &'a HashMap<&'a str, &'a [FieldRule]>,
    input: &'a Map<String, Value>,
    attributes: &'a [(String, String)],
    declared: &'a HashSet<String>,
    timezone: &'a std::result::Result<TimeZone, String>,
    settings: &'a FormSettings,
    uploads: &'a Uploads,
    client_ip: Option<IpAddr>,
}

const NUMERIC_RULES: [&str; 3] = ["decimal", "integer", "numeric"];
const ARRAY_RULES: [&str; 2] = ["array", "list"];

pub(crate) fn validator(
    rules: &[(String, Vec<FieldRule>)],
    declared: &HashSet<String>,
    attributes: &[(String, String)],
    input: &Map<String, Value>,
    settings: &FormSettings,
    uploads: &Uploads,
    client_ip: Option<IpAddr>,
) -> Result<Rules> {
    let mut validator = Rules::new();
    let application_timezone = timezone(settings.timezone());
    let by_name: HashMap<&str, &[FieldRule]> = rules
        .iter()
        .rev()
        .map(|(name, rules)| (name.as_str(), rules.as_slice()))
        .collect();

    for (name, field_rules) in rules {
        let context = Context {
            size: size_context(field_rules),
            has_array_rule: field_rules
                .iter()
                .any(|rule| rule.as_named() == Some("array")),
            format: date_format(field_rules),
            rules: &by_name,
            input,
            attributes,
            declared,
            timezone: &application_timezone,
            settings,
            uploads,
            client_ip,
        };
        let mut translated = Vec::new();

        let entries_of = entries_of(name);

        for rule in field_rules {
            match (rule.name(), entries_of) {
                ("nullable", Some(list)) => validator = validator.nullable_items(list),
                ("nullable", None) => validator = validator.nullable(name.as_str()),
                ("sometimes", Some(_)) => {}
                ("sometimes", None) => validator = validator.sometimes(name.as_str()),
                _ => {
                    let result = match Condition::of(rule.name()) {
                        Some(condition) => required_when(condition, rule, &context),
                        None => translate(rule, &context).map(Some),
                    };

                    translated.extend(result.map_err(|problem| {
                        Error::Definition(format!(
                            "the rule \"{}\" on field \"{name}\" {problem}",
                            rule.as_named().unwrap_or(rule.name())
                        ))
                    })?);
                }
            }
        }

        validator = match entries_of {
            Some(list) if is_null_without_rules(list, input, &by_name) => {
                validator.nullable(list).each_value(list, translated)
            }
            Some(list) if data::get(input, list).is_some_and(Value::is_object) => {
                validator.keyed(list).each_value(list, translated)
            }
            Some(list) => validator.each_value(list, translated),
            None => validator.field(name.as_str(), translated),
        };
    }

    let named: HashSet<&str> = attributes.iter().map(|(name, _)| name.as_str()).collect();
    let mut labelled_names = named.clone();

    for (name, label) in attributes {
        if !name.contains('*') {
            validator = validator.label(name.as_str(), label.as_str());
            continue;
        }

        let labelled = rules
            .iter()
            .map(|(rule_name, _)| rule_name)
            .filter(|rule_name| {
                *rule_name == name
                    || (!named.contains(rule_name.as_str()) && matches_pattern(name, rule_name))
            });

        for rule_name in labelled {
            labelled_names.insert(rule_name.as_str());
            validator = match entries_of(rule_name) {
                Some(list) => validator.item_label(list, label.as_str()),
                None => validator.label(rule_name.as_str(), label.as_str()),
            };
        }
    }

    let implicit = rules.iter().map(|(name, _)| name.as_str()).filter(|name| {
        !declared.contains(*name) && !labelled_names.contains(name) && entries_of(name).is_none()
    });

    for name in implicit {
        validator = validator.label(name, name);
    }

    Ok(validator)
}

fn is_null_without_rules(
    list: &str,
    input: &Map<String, Value>,
    rules: &HashMap<&str, &[FieldRule]>,
) -> bool {
    data::get(input, list).is_some_and(Value::is_null)
        && rules.get(list).is_none_or(|own| own.is_empty())
}

fn matches_pattern(pattern: &str, name: &str) -> bool {
    let mut segments = name.split('.');

    pattern.split('.').all(|expected| {
        segments
            .next()
            .is_some_and(|segment| expected == "*" || expected == segment)
    }) && segments.next().is_none()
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
        FieldRule::In(values) => return Ok(choices(values.clone(), context)),
        FieldRule::Charset(charset) => {
            return charset
                .regex()
                .map(|regex| Rule::custom(CharsetRule(regex)))
                .ok_or_else(|| {
                    "is not the inside of a regular expression character class".to_owned()
                });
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
                .get(other.as_str())
                .and_then(|rules| date_format(rules)),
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
            sized(Size::Between(size, min, max), context)
        }
        "boolean" => Rule::custom(Boolean),
        "confirmed" => Rule::confirmed(),
        "date" => Rule::custom(CalendarDate),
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
        "extensions" => upload(FileCheck::Extensions(listed(parameters)?), context),
        "file" => upload(FileCheck::File, context),
        "ends_with" => Rule::ends_with(parameters),
        "filled" => Rule::filled(),
        "gt" => Rule::gt(field(&parameters)?),
        "gte" => Rule::gte(field(&parameters)?),
        "hex_color" => Rule::hex_color(),
        "image" => upload(FileCheck::Image, context),
        "in" => choices(parameters, context),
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
            sized(Size::Max(size, max), context)
        }
        "max_digits" => Rule::max_digits(count(&parameters)?),
        "mimes" => upload(FileCheck::Mimes(listed(parameters)?), context),
        "mimetypes" => upload(FileCheck::MimeTypes(listed(parameters)?), context),
        "min" => {
            let [min] = limits::<1>(&parameters)?;
            sized(Size::Min(size, min), context)
        }
        "min_digits" => Rule::min_digits(count(&parameters)?),
        "missing" => Rule::missing(),
        "multiple_of" => Rule::multiple_of(number(&parameters)?),
        "not_in" => Rule::not_one_of(parameters),
        "not_regex" => pattern_rule(Matching::NotRegex, &pattern(&parameters)?)?,
        "numeric" => Rule::custom(Numeric),
        "present" => Rule::present(),
        "recaptcha" => recaptcha(&parameters, context),
        "regex" => pattern_rule(Matching::Regex, &pattern(&parameters)?)?,
        "prohibited" => Rule::prohibited(),
        "required" => Rule::required(),
        "required_with" => Rule::required_with(fields(parameters)?),
        "required_with_all" => Rule::required_with_all(fields(parameters)?),
        "required_without" => Rule::required_without(fields(parameters)?),
        "required_without_all" => Rule::required_without_all(fields(parameters)?),
        "same" => Rule::same(field(&parameters)?),
        "size" => {
            let [exact] = limits::<1>(&parameters)?;
            sized(Size::Exact(size, exact), context)
        }
        "starts_with" => Rule::starts_with(parameters),
        "string" => Rule::string(),
        "timezone" => Rule::timezone(),
        "ulid" => Rule::ulid(),
        "uppercase" => Rule::uppercase(),
        "url" => url_rule(&parameters)?,
        "uuid" => Rule::uuid(None),
        _ => return Err("has no Laravel Rust counterpart yet".to_owned()),
    };

    Ok(translated)
}

fn required_when(
    condition: Condition,
    rule: &FieldRule,
    context: &Context<'_>,
) -> std::result::Result<Option<Rule>, String> {
    let parameters = rule.parameters();
    let other = Condition::other_field(&parameters)?;
    let dependency = Dependency {
        actual: data::get(context.input, other),
        other_label: displayable_attribute(other, context),
        other_is_boolean: context
            .rules
            .get(other)
            .is_some_and(|rules| rules.iter().any(|rule| rule.as_named() == Some("boolean"))),
    };

    Ok(condition.required_rule(&parameters, &dependency))
}

fn displayable_attribute(name: &str, context: &Context<'_>) -> String {
    let label = context
        .attributes
        .iter()
        .find(|(attribute, _)| attribute == name)
        .or_else(|| {
            context
                .attributes
                .iter()
                .find(|(attribute, _)| attribute.contains('*') && matches_pattern(attribute, name))
        });

    if let Some((_, label)) = label {
        return label.clone();
    }

    let is_implicit = !context.declared.contains(name)
        && context
            .declared
            .iter()
            .any(|declared| declared.contains('*') && matches_pattern(declared, name));

    if is_implicit {
        return name.to_owned();
    }

    snake_case(name).replace('_', " ")
}

fn recaptcha(parameters: &[String], context: &Context<'_>) -> Rule {
    let settings = context.settings;

    Rule::custom(Recaptcha {
        action: parameters
            .first()
            .cloned()
            .unwrap_or_else(|| settings.recaptcha_default_action().to_owned()),
        min_score: parameters.get(1).map_or_else(
            || settings.recaptcha_default_score(),
            |score| php_float_cast(score),
        ),
        enabled: settings.recaptcha_enabled(),
        secret_key: settings.recaptcha_secret_key().to_owned(),
        client_ip: context.client_ip,
        messages: RecaptchaMessages {
            validation_failed: recaptcha_translation(settings.locale(), "validation-failed"),
            not_configured: recaptcha_translation(settings.locale(), "not-configured"),
        },
    })
}

fn choices(values: Vec<String>, context: &Context<'_>) -> Rule {
    if context.has_array_rule {
        return Rule::custom(Choices(values));
    }

    Rule::one_of(values)
}

fn sized(size: Size, context: &Context<'_>) -> Rule {
    Rule::custom(SizeRule {
        size,
        uploads: context.uploads.clone(),
    })
}

fn upload(check: FileCheck, context: &Context<'_>) -> Rule {
    Rule::custom(UploadRule {
        check,
        uploads: context.uploads.clone(),
    })
}

fn listed(parameters: Vec<String>) -> std::result::Result<Vec<String>, String> {
    if parameters.is_empty() {
        return Err("needs at least one value".to_owned());
    }

    Ok(parameters)
}

fn pattern(parameters: &[String]) -> std::result::Result<String, String> {
    match parameters {
        [pattern] => Ok(pattern.clone()),
        _ => Err("needs a pattern between delimiters, such as /^[a-z]+$/".to_owned()),
    }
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
