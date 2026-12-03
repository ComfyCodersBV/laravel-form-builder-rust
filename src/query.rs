use serde_json::{Map, Value};

const MAXIMUM_NESTING: usize = 32;
const MAXIMUM_INPUT_VARIABLES: usize = 1000;

pub(crate) fn parse_query(query_string: &str) -> Map<String, Value> {
    let mut query = Map::new();

    for (key, value) in form_urlencoded::parse(query_string.trim_start_matches('?').as_bytes())
        .take(MAXIMUM_INPUT_VARIABLES)
    {
        let Some(path) = key_path(&key) else {
            continue;
        };

        insert(&mut query, &path, value.into_owned());
    }

    query
        .into_iter()
        .map(|(key, value)| (key, into_lists(value)))
        .collect()
}

fn key_path(key: &str) -> Option<Vec<String>> {
    let (base, mut rest) = match key.find('[') {
        Some(index) if key[index..].contains(']') => (&key[..index], &key[index..]),
        _ => (key, ""),
    };

    let base: String = base
        .chars()
        .map(|character| match character {
            ' ' | '.' | '[' => '_',
            other => other,
        })
        .collect();

    if base.is_empty() {
        return None;
    }

    let mut path = vec![base];

    while let Some(segment) = rest.strip_prefix('[') {
        let Some(end) = segment.find(']') else {
            break;
        };

        path.push(segment[..end].to_owned());
        rest = &segment[end + 1..];

        if path.len() > MAXIMUM_NESTING {
            return None;
        }
    }

    Some(path)
}

fn insert(target: &mut Map<String, Value>, path: &[String], value: String) {
    let Some((segment, rest)) = path.split_first() else {
        return;
    };

    let key = if segment.is_empty() {
        next_index(target).to_string()
    } else {
        segment.clone()
    };

    if rest.is_empty() {
        target.insert(key, Value::String(value));

        return;
    }

    let child = target
        .entry(key)
        .and_modify(|existing| {
            if !existing.is_object() {
                *existing = Value::Object(Map::new());
            }
        })
        .or_insert_with(|| Value::Object(Map::new()));

    if let Value::Object(child) = child {
        insert(child, rest, value);
    }
}

fn next_index(map: &Map<String, Value>) -> u64 {
    map.keys()
        .filter_map(|key| key.parse::<u64>().ok())
        .max()
        .map_or(0, |index| index + 1)
}

fn into_lists(value: Value) -> Value {
    let Value::Object(map) = value else {
        return value;
    };

    let is_list = map
        .keys()
        .enumerate()
        .all(|(index, key)| key == &index.to_string());

    if is_list {
        return Value::Array(map.into_values().map(into_lists).collect());
    }

    Value::Object(
        map.into_iter()
            .map(|(key, value)| (key, into_lists(value)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse_query;

    #[test]
    fn it_reads_the_query_like_php_with_mangled_names_and_lists() {
        assert_eq!(
            serde_json::Value::Object(parse_query(
                "title=Hi&tags[]=a&tags[]=b&user.name=Ada&page[2=3&title=Hello"
            )),
            json!({
                "title": "Hello",
                "tags": ["a", "b"],
                "user_name": "Ada",
                "page_2": "3",
            })
        );
    }
}
