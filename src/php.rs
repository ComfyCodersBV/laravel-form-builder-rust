use serde_json::Value;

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::empty_objects_as_lists;

    #[test]
    fn it_sends_empty_maps_as_lists_like_php_arrays() {
        assert_eq!(
            empty_objects_as_lists(&json!({ "a": {}, "b": [{}], "c": { "d": 1 } })),
            json!({ "a": [], "b": [[]], "c": { "d": 1 } })
        );
    }
}
