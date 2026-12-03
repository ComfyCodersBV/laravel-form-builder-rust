use serde_json::{Map, Value};

pub(crate) fn get<'a>(data: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut segments = path.split('.');
    let mut current = data.get(segments.next()?)?;

    for segment in segments {
        current = match current {
            Value::Object(object) => object.get(segment)?,
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }

    Some(current)
}

pub(crate) fn set(data: &mut Map<String, Value>, path: &str, value: Value) {
    let Some((first, rest)) = path.split_once('.') else {
        data.insert(path.to_owned(), value);
        return;
    };

    let child = data
        .entry(first.to_owned())
        .or_insert_with(|| Value::Object(Map::new()));

    if !child.is_object() {
        *child = Value::Object(Map::new());
    }

    if let Value::Object(child) = child {
        set(child, rest, value);
    }
}

pub(crate) fn forget(data: &mut Map<String, Value>, path: &str) {
    let Some((first, rest)) = path.split_once('.') else {
        data.shift_remove(path);
        return;
    };

    if let Some(Value::Object(child)) = data.get_mut(first) {
        forget(child, rest);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{forget, get, set};

    fn map(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        }
    }

    #[test]
    fn it_reads_writes_and_forgets_dotted_paths_like_laravels_arr() {
        let mut data = map(json!({ "user": { "name": "Ada", "roles": ["admin"] }, "title": "x" }));

        assert_eq!(get(&data, "user.name"), Some(&json!("Ada")));
        assert_eq!(get(&data, "user.roles.0"), Some(&json!("admin")));
        assert_eq!(get(&data, "user.missing"), None);

        set(&mut data, "user.email", json!("ada@example.com"));
        set(&mut data, "title.sub", json!(1));
        forget(&mut data, "user.name");

        assert_eq!(
            Value::Object(data),
            json!({ "user": { "roles": ["admin"], "email": "ada@example.com" }, "title": { "sub": 1 } })
        );
    }
}
