use std::cell::RefCell;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use laravel::http::{Request, UploadedFile};
use laravel::validation::__private::{Decoded, Project, ProjectContext};
use laravel::validation::{InputValue, Rules, Validate, ValidatesRequest, ValidationError};
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

const MARKER: &str = "\u{0}upload";
const MULTIPART: &str = "multipart/form-data";

std::thread_local! {
    static FILE_PATTERNS: RefCell<Option<Vec<Vec<String>>>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Uploads(Arc<Vec<(String, UploadedFile)>>);

impl Uploads {
    pub(crate) async fn collect(
        request: &Request,
        patterns: Vec<Vec<String>>,
    ) -> Result<Self, ValidationError> {
        let is_multipart = request
            .header("content-type")
            .is_some_and(|kind| kind.to_ascii_lowercase().starts_with(MULTIPART));

        if patterns.is_empty() || !is_multipart {
            return Ok(Self::default());
        }

        let submitted = WithPatterns {
            patterns,
            future: Box::pin(request.validate::<Submitted>()),
        }
        .await?;

        Ok(Self(Arc::new(submitted.files)))
    }

    pub(crate) fn place(&self, input: &mut Map<String, Value>) {
        strip_markers(input);

        for (index, (path, _)) in self.0.iter().enumerate() {
            let segments: Vec<&str> = path.split('.').collect();
            let mut placeholder = Map::new();

            placeholder.insert(MARKER.to_owned(), Value::from(index));
            place_at(input, &segments, Value::Object(placeholder));
        }
    }

    pub(crate) fn file(&self, value: Option<&InputValue>, path: &str) -> Option<&UploadedFile> {
        let InputValue::Number(index) = value?.get(MARKER)? else {
            return None;
        };
        let (stored_path, file) = self.0.get(usize::try_from(index.as_u64()?).ok()?)?;

        (stored_path == path).then_some(file)
    }

    pub(crate) fn take(&self, values: &mut Map<String, Value>) -> Vec<(String, UploadedFile)> {
        let mut taken = Vec::new();
        let keys: Vec<String> = values.keys().cloned().collect();

        for key in keys {
            let Some(value) = values.get_mut(&key) else {
                continue;
            };

            if self.take_from(value, &key, &mut taken) {
                values.shift_remove(&key);
            }
        }

        taken
    }

    fn take_from(
        &self,
        value: &mut Value,
        path: &str,
        taken: &mut Vec<(String, UploadedFile)>,
    ) -> bool {
        if let Some(file) = self.placeholder_file(value, path) {
            taken.push((path.to_owned(), file.clone()));

            return true;
        }

        match value {
            Value::Object(entries) => {
                let before = entries.len();
                let is_list = entries.keys().all(|key| is_index(key));

                entries
                    .retain(|key, child| !self.take_from(child, &format!("{path}.{key}"), taken));

                is_list && before > 0 && entries.is_empty()
            }
            Value::Array(items) => {
                let before = items.len();
                let mut index = 0;

                items.retain_mut(|item| {
                    let child_path = format!("{path}.{index}");
                    index += 1;

                    !self.take_from(item, &child_path, taken)
                });

                before > 0 && items.is_empty()
            }
            _ => false,
        }
    }

    fn placeholder_file(&self, value: &Value, path: &str) -> Option<&UploadedFile> {
        let index = value.as_object()?.get(MARKER)?.as_u64()?;
        let (stored_path, file) = self.0.get(usize::try_from(index).ok()?)?;

        (stored_path == path).then_some(file)
    }
}

fn is_index(key: &str) -> bool {
    let is_digits = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit());

    is_digits && (key == "0" || !key.starts_with('0'))
}

fn strip_markers(input: &mut Map<String, Value>) {
    input.shift_remove(MARKER);

    for value in input.values_mut() {
        strip_value_markers(value);
    }
}

fn strip_value_markers(value: &mut Value) {
    match value {
        Value::Object(entries) => strip_markers(entries),
        Value::Array(items) => items.iter_mut().for_each(strip_value_markers),
        _ => {}
    }
}

pub(crate) fn is_placeholder(value: Option<&InputValue>) -> bool {
    value.and_then(|value| value.get(MARKER)).is_some()
}

fn place_at(container: &mut Map<String, Value>, segments: &[&str], value: Value) {
    let Some((first, rest)) = segments.split_first() else {
        return;
    };

    if rest.is_empty() {
        container.insert((*first).to_owned(), value);
        return;
    }

    let child = container
        .entry((*first).to_owned())
        .or_insert_with(|| Value::Object(Map::new()));

    place_in(child, rest, value);
}

fn place_in(target: &mut Value, segments: &[&str], value: Value) {
    if let Value::Array(items) = target
        && let Some((first, rest)) = segments.split_first()
        && let Ok(index) = first.parse::<usize>()
        && index <= items.len()
    {
        if index == items.len() {
            items.push(Value::Object(Map::new()));
        }

        if rest.is_empty() {
            items[index] = value;
            return;
        }

        place_in(&mut items[index], rest, value);
        return;
    }

    if !target.is_object() {
        *target = Value::Object(Map::new());
    }

    if let Value::Object(entries) = target {
        place_at(entries, segments, value);
    }
}

struct WithPatterns<F> {
    patterns: Vec<Vec<String>>,
    future: Pin<Box<F>>,
}

impl<F: Future> Future for WithPatterns<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();

        FILE_PATTERNS.with(|patterns| *patterns.borrow_mut() = Some(this.patterns.clone()));
        let result = this.future.as_mut().poll(context);
        FILE_PATTERNS.with(|patterns| patterns.borrow_mut().take());

        result
    }
}

struct Submitted {
    files: Vec<(String, UploadedFile)>,
}

impl<'de> serde::Deserialize<'de> for Submitted {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let patterns = FILE_PATTERNS
            .with(|patterns| patterns.borrow().clone())
            .unwrap_or_default();
        let found = RefCell::new(Vec::new());
        let remaining: Vec<&[String]> = patterns.iter().map(Vec::as_slice).collect();

        Node {
            remaining,
            path: String::new(),
            found: &found,
        }
        .deserialize(deserializer)?;

        Ok(Self {
            files: found.into_inner(),
        })
    }
}

impl Project for Submitted {
    fn project<'a>(
        &'a self,
        _: Option<&'a InputValue>,
        _: &str,
        _: &ProjectContext,
    ) -> Decoded<'a> {
        Decoded::Missing
    }
}

impl Validate for Submitted {
    fn declared_rules() -> Rules {
        Rules::new()
    }
}

impl ValidatesRequest for Submitted {
    fn authorize(_: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        std::future::ready(Ok(true))
    }
}

struct Node<'p> {
    remaining: Vec<&'p [String]>,
    path: String,
    found: &'p RefCell<Vec<(String, UploadedFile)>>,
}

impl<'p> Node<'p> {
    fn child(&self, key: &str) -> Option<Node<'p>> {
        let remaining: Vec<&'p [String]> = self
            .remaining
            .iter()
            .filter_map(|pattern| {
                let (first, rest) = pattern.split_first()?;

                (first == "*" || first == key).then_some(rest)
            })
            .collect();

        if remaining.is_empty() {
            return None;
        }

        let path = match self.path.is_empty() {
            true => key.to_owned(),
            false => format!("{}.{key}", self.path),
        };

        Some(Node {
            remaining,
            path,
            found: self.found,
        })
    }
}

impl<'de> DeserializeSeed<'de> for Node<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        if !self.path.is_empty() && self.remaining.iter().any(|pattern| pattern.is_empty()) {
            let file = deserializer.deserialize_option(FileVisitor)?;

            if let Some(file) = file {
                self.found.borrow_mut().push((self.path, file));
            }

            return Ok(());
        }

        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Node<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("form input")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            match self.child(&key) {
                Some(child) => map.next_value_seed(child)?,
                None => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }

        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        let mut index = 0usize;

        loop {
            let found = match self.child(&index.to_string()) {
                Some(child) => items.next_element_seed(child)?.is_some(),
                None => items.next_element::<IgnoredAny>()?.is_some(),
            };

            if !found {
                return Ok(());
            }

            index += 1;
        }
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<(), E> {
        Ok(())
    }
}

struct FileVisitor;

impl<'de> Visitor<'de> for FileVisitor {
    type Value = Option<UploadedFile>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an uploaded file or another value")
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        Ok(<UploadedFile as serde::Deserialize>::deserialize(deserializer).ok())
    }
}
