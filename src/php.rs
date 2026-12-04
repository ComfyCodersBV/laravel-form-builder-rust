use serde_json::{Map, Number, Value};

const PHP_PRECISION: usize = 14;
const LARGEST_WHOLE_FLOAT: f64 = 1e15;

pub(crate) fn empty_objects_as_lists(value: &Value) -> Value {
    match value {
        Value::Object(object) if object.is_empty() => Value::Array(Vec::new()),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| (key.clone(), empty_objects_as_lists(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(empty_objects_as_lists).collect()),
        other => other.clone(),
    }
}

pub(crate) fn php_number_string(number: &Number) -> String {
    match number.as_f64() {
        Some(float) if number.is_f64() => php_float_string(float),
        _ => number.to_string(),
    }
}

pub(crate) fn php_float_string(float: f64) -> String {
    if float.fract() == 0.0 && float.abs() < LARGEST_WHOLE_FLOAT {
        return format!("{float:.0}");
    }

    let rounded = format!("{float:.precision$e}", precision = PHP_PRECISION - 1)
        .parse::<f64>()
        .unwrap_or(float);

    rounded.to_string()
}

pub(crate) fn numeric_string(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches(|character: char| " \t\n\r\x0B\x0C".contains(character));
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let (mantissa, exponent) = digits
        .split_once(['e', 'E'])
        .map_or((digits, None), |(mantissa, exponent)| {
            (mantissa, Some(exponent))
        });
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());

    if (whole.is_empty() && fraction.is_empty()) || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }

    if let Some(exponent) = exponent {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);

        if exponent.is_empty() || !all_digits(exponent) {
            return None;
        }
    }

    trimmed.parse::<f64>().ok()
}

pub(crate) fn php_float_cast(text: &str) -> f64 {
    let trimmed = text.trim_start_matches(|character: char| " \t\n\r\x0B\x0C".contains(character));

    (1..=trimmed.len())
        .rev()
        .filter(|end| trimmed.is_char_boundary(*end))
        .find_map(|end| numeric_string(&trimmed[..end]))
        .unwrap_or(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PhpNumber {
    Integer(i64),
    Overflowed(f64),
    Float(f64),
}

pub(crate) fn php_number(text: &str) -> Option<PhpNumber> {
    let value = numeric_string(text)?;
    let trimmed = text.trim_matches(|character: char| " \t\n\r\x0B\x0C".contains(character));

    if trimmed.contains(['.', 'e', 'E']) {
        return Some(PhpNumber::Float(value));
    }

    Some(
        trimmed
            .parse::<i64>()
            .map_or(PhpNumber::Overflowed(value), PhpNumber::Integer),
    )
}

pub(crate) fn loosely_equal_strings(left: &str, right: &str) -> bool {
    let (Some(left_number), Some(right_number)) = (php_number(left), php_number(right)) else {
        return left == right;
    };

    match (left_number, right_number) {
        (PhpNumber::Integer(left), PhpNumber::Integer(right)) => left == right,
        (PhpNumber::Integer(_), PhpNumber::Overflowed(_))
        | (PhpNumber::Overflowed(_), PhpNumber::Integer(_)) => false,
        (PhpNumber::Overflowed(left_value), PhpNumber::Overflowed(right_value))
            if left_value == right_value =>
        {
            left == right
        }
        (PhpNumber::Integer(integer), PhpNumber::Float(float))
        | (PhpNumber::Float(float), PhpNumber::Integer(integer)) => integer as f64 == float,
        (
            PhpNumber::Float(left_value) | PhpNumber::Overflowed(left_value),
            PhpNumber::Float(right_value) | PhpNumber::Overflowed(right_value),
        ) => {
            if left_value == right_value && !left_value.is_finite() {
                return left == right;
            }

            left_value == right_value
        }
    }
}

pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(boolean) => *boolean,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(object) => !object.is_empty(),
    }
}

pub(crate) fn loosely_equal(value: &Value, other: &Value) -> bool {
    match (value, other) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => truthy(value) == truthy(other),
        (Value::Null, Value::Null) => true,
        (Value::Null, _) | (_, Value::Null) => !truthy(value) && !truthy(other),
        (Value::String(left), Value::String(right)) => loosely_equal_strings(left, right),
        (Value::Number(number), Value::String(text))
        | (Value::String(text), Value::Number(number)) => {
            match (number.as_f64(), numeric_string(text)) {
                (Some(left), Some(right)) => left == right,
                _ => php_number_string(number) == *text,
            }
        }
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        _ => value == other,
    }
}

pub(crate) fn php_string(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::Number(number) => php_number_string(number),
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => "Array".to_owned(),
    }
}

pub(crate) fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

pub(crate) fn array_key(key: &str) -> Value {
    match integer_key(key) {
        Some(integer) => Value::from(integer),
        None => Value::String(key.to_owned()),
    }
}

pub(crate) fn php_arrays(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(php_arrays).collect()),
        Value::Object(object) if is_list(&object) => Value::Array(
            object
                .into_iter()
                .map(|(_, item)| php_arrays(item))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, item)| (key, php_arrays(item)))
                .collect(),
        ),
        other => other,
    }
}

pub(crate) fn array_entries(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        Value::Object(object) => object
            .iter()
            .map(|(key, item)| (key.clone(), item))
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn is_array(value: &Value) -> bool {
    matches!(value, Value::Array(_) | Value::Object(_))
}

fn is_list(object: &Map<String, Value>) -> bool {
    keys_form_a_list(object.keys().map(String::as_str))
}

pub(crate) fn keys_form_a_list<'a>(keys: impl IntoIterator<Item = &'a str>) -> bool {
    keys.into_iter()
        .enumerate()
        .all(|(index, key)| integer_key(key) == i64::try_from(index).ok())
}

fn integer_key(key: &str) -> Option<i64> {
    let digits = key.strip_prefix('-').unwrap_or(key);
    let canonical = match digits.as_bytes() {
        [b'0'] => digits.len() == key.len(),
        [first, rest @ ..] => (b'1'..=b'9').contains(first) && rest.iter().all(u8::is_ascii_digit),
        [] => false,
    };

    if !canonical {
        return None;
    }

    key.parse::<i64>().ok()
}

pub(crate) fn raw_url_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                return char::from(byte).to_string();
            }

            format!("%{byte:02X}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        array_key, empty_objects_as_lists, loosely_equal, loosely_equal_strings, numeric_string,
        php_arrays, php_float_cast, php_float_string, raw_url_encode,
    };

    #[test]
    fn it_encodes_like_rawurlencode() {
        assert_eq!(raw_url_encode("6Lc-AbC_9.x~"), "6Lc-AbC_9.x~");
        assert_eq!(
            raw_url_encode("a\"></script> é+&*"),
            "a%22%3E%3C%2Fscript%3E%20%C3%A9%2B%26%2A"
        );
    }

    #[test]
    fn it_casts_the_leading_number_of_a_text_to_a_float_like_php() {
        assert_eq!(php_float_cast("  0.7abc"), 0.7);
        assert_eq!(php_float_cast("abc"), 0.0);
        assert_eq!(php_float_cast(".5"), 0.5);
        assert_eq!(php_float_cast("1e3x"), 1000.0);
        assert_eq!(php_float_cast("-2.5e-1z"), -0.25);
    }

    #[test]
    fn it_reads_numeric_strings_like_is_numeric() {
        for numeric in ["1", " 1", "1 ", "-1.5", "+.5", "1.", "1e3", "1E-3"] {
            assert!(numeric_string(numeric).is_some(), "{numeric} is numeric");
        }

        for text in ["", ".", "e3", "1e", "0x1A", "inf", "NaN", "1 2", "1,5"] {
            assert!(numeric_string(text).is_none(), "{text} is not numeric");
        }
    }

    #[test]
    fn it_compares_loosely_like_php_8() {
        assert!(loosely_equal(&json!("1"), &json!("01")));
        assert!(loosely_equal(&json!(1), &json!("1")));
        assert!(loosely_equal(&json!("abc"), &json!(true)));
        assert!(loosely_equal(&json!("0"), &json!(false)));
        assert!(!loosely_equal(&json!("abc"), &json!("ABC")));
        assert!(!loosely_equal(&json!(0), &json!("a")));
        assert!(!loosely_equal(&json!(["a"]), &json!("a")));
    }

    #[test]
    fn it_compares_numeric_strings_like_php_8() {
        let cases = [
            ("9007199254740992", "9007199254740993", false),
            ("9223372036854775808", "9223372036854775809", false),
            ("9223372036854775808", "9223372036854775808 ", false),
            ("9223372036854775808", " 9223372036854775808", false),
            ("09223372036854775808", "9223372036854775808", false),
            ("9223372036854775807", "9223372036854775808", false),
            ("9223372036854775808", "9.223372036854775808e18", true),
            ("9007199254740993", "9007199254740992.0", true),
            ("1", "01", true),
            ("1", "1.0", true),
            ("1", " 1", true),
            ("1", "1 ", true),
            ("+1", "1", true),
            ("-0", "0", true),
            ("1e999", "2e999", false),
            ("1e999", "1e999", true),
            ("-9223372036854775808", "-9223372036854775808.0", true),
            ("-9223372036854775809", "-9223372036854775810", false),
            ("9223372036854775807", "09223372036854775807", true),
            ("1e3", "1000", true),
            ("-9223372036854775809", "9223372036854775809", false),
        ];

        for (left, right, equal) in cases {
            assert_eq!(
                loosely_equal_strings(left, right),
                equal,
                "{left:?} == {right:?}"
            );
            assert_eq!(
                loosely_equal_strings(right, left),
                equal,
                "{right:?} == {left:?}"
            );
        }
    }

    #[test]
    fn it_sends_empty_maps_as_lists_like_php_arrays() {
        assert_eq!(
            empty_objects_as_lists(&json!({ "a": {}, "b": [{}], "c": { "d": 1 } })),
            json!({ "a": [], "b": [[]], "c": { "d": 1 } })
        );
    }

    #[test]
    fn it_casts_floats_to_strings_like_php() {
        assert_eq!(php_float_string(2.0), "2");
        assert_eq!(php_float_string(-0.0), "-0");
        assert_eq!(php_float_string(1.5), "1.5");
        assert_eq!(php_float_string(0.1 + 0.2), "0.3");
    }

    #[test]
    fn it_reads_maps_with_the_keys_of_a_list_as_lists_like_php_arrays() {
        assert_eq!(
            php_arrays(json!({ "0": "a", "1": { "0": "b" }, "x": 1 })),
            json!({ "0": "a", "1": ["b"], "x": 1 })
        );
        assert_eq!(
            php_arrays(json!({ "0": "a", "1": { "1": "b" } })),
            json!(["a", { "1": "b" }])
        );
        assert_eq!(
            php_arrays(json!({ "1": "a", "0": "b" })),
            json!({ "1": "a", "0": "b" })
        );
        assert_eq!(array_key("12"), json!(12));
        assert_eq!(array_key("-3"), json!(-3));

        for text in ["012", "-0", "1.5", "x", "", "99999999999999999999"] {
            assert_eq!(array_key(text), json!(text), "{text} stays a string key");
        }
    }
}
