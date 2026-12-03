use serde_json::{Number, Value};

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{empty_objects_as_lists, php_float_string};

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
}
