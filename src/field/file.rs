use serde_json::{Map, Value};

use super::{Field, Variant, kind};
use crate::rule::FieldRule;
use crate::safe_href::SafeHref;

pub trait Upload {}

impl Upload for kind::File {}
impl Upload for kind::Files {}

#[derive(Debug, Clone, Default)]
pub(crate) struct FileOptions {
    pub(crate) current_files: Option<Vec<Map<String, Value>>>,
    pub(crate) file_rules: Vec<FieldRule>,
    pub(crate) mimetypes_rule: Option<FieldRule>,
}

#[must_use]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentFile {
    key: Option<String>,
    name: Option<String>,
    size: Option<i64>,
    url: Option<String>,
}

impl CurrentFile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key(mut self, key: impl ToString) -> Self {
        self.key = Some(key.to_string());
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn size(mut self, size: i64) -> Self {
        self.size = Some(size);
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    fn describe(self, index: usize) -> Map<String, Value> {
        let url = self.url.filter(|url| is_current_url(url));
        let name = self.name.unwrap_or_else(|| {
            url.as_deref()
                .map(|url| php_basename(url_path(url)).to_owned())
                .unwrap_or_default()
        });
        let mut description = Map::new();

        description.insert(
            "key".to_owned(),
            Value::String(self.key.unwrap_or_else(|| index.to_string())),
        );
        description.insert("name".to_owned(), Value::String(name));

        if let Some(size) = self.size {
            description.insert("size".to_owned(), Value::from(size));
        }

        if let Some(url) = url {
            description.insert("url".to_owned(), Value::String(url));
        }

        description
    }
}

impl Field<kind::File> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::upload(name)
    }
}

impl Field<kind::Files> {
    pub fn make(name: impl Into<String>) -> Self {
        Self::upload(name).multiple(true)
    }

    pub fn current_files(mut self, files: impl IntoIterator<Item = CurrentFile>) -> Self {
        self.state.attributes.shift_remove("currentUrl");
        self.state.attributes.shift_remove("currentName");

        let described: Vec<Map<String, Value>> = files
            .into_iter()
            .enumerate()
            .map(|(index, file)| file.describe(index))
            .collect();

        if described.is_empty() {
            self.set_current_files(None);
            self.state.attributes.shift_remove("currentFiles");

            return self;
        }

        let value = Value::Array(described.iter().cloned().map(Value::Object).collect());
        self.set_current_files(Some(described));

        self.attribute("currentFiles", value)
    }

    pub fn file_rules(mut self, rules: impl IntoIterator<Item = impl Into<FieldRule>>) -> Self {
        let rules: Vec<FieldRule> = rules
            .into_iter()
            .map(Into::into)
            .flat_map(|rule| match rule {
                FieldRule::Named(text) => text
                    .split('|')
                    .map(|part| FieldRule::Named(part.to_owned()))
                    .collect(),
                other => vec![other],
            })
            .collect();

        if let Variant::File(options) = &mut self.state.variant {
            options.file_rules = rules;
        }

        self
    }
}

impl<K: Upload> Field<K> {
    fn upload(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("file", name);
        field.state.variant = Variant::File(FileOptions::default());
        field
    }

    pub fn accept(mut self, mimetypes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mimetypes: Vec<String> = mimetypes.into_iter().map(Into::into).collect();
        let rule = FieldRule::from(format!("mimetypes:{}", mimetypes.join(",")));

        if let Variant::File(options) = &mut self.state.variant
            && let Some(previous) = options.mimetypes_rule.replace(rule.clone())
        {
            self.state.rules.retain(|existing| *existing != previous);
        }

        self.state.rules.push(rule);

        self.attribute("accept", mimetypes)
    }

    pub fn current(self, url: impl Into<String>) -> Self {
        let url = url.into();
        let name = php_basename(url_path(&url)).to_owned();

        self.current_as(url, name)
    }

    pub fn current_as(mut self, url: impl Into<String>, name: impl Into<String>) -> Self {
        let url = url.into();

        self.set_current_files(None);
        self.state.attributes.shift_remove("currentFiles");

        if !is_current_url(&url) {
            self.state.attributes.shift_remove("currentUrl");
            self.state.attributes.shift_remove("currentName");

            return self;
        }

        self.attribute("currentUrl", url)
            .attribute("currentName", name.into())
    }

    pub fn preview(self, preview: bool) -> Self {
        self.attribute("preview", preview)
    }

    pub fn multiple(self, multiple: bool) -> Self {
        if !multiple {
            return self;
        }

        self.attribute("multiple", true)
    }

    pub fn removable(mut self, removable: bool) -> Self {
        self.state.remove_flag = removable.then(|| format!("remove_{}", self.state.name));
        self
    }

    pub fn remove_flag(mut self, flag: impl Into<String>) -> Self {
        self.state.remove_flag = Some(flag.into());
        self
    }

    fn set_current_files(&mut self, files: Option<Vec<Map<String, Value>>>) {
        if let Variant::File(options) = &mut self.state.variant {
            options.current_files = files;
        }
    }
}

impl FileOptions {
    pub(crate) fn rules(&self, rules: &[FieldRule], multiple: bool) -> Vec<FieldRule> {
        let rules: Vec<FieldRule> = rules
            .iter()
            .filter(|rule| !multiple || self.mimetypes_rule.as_ref() != Some(*rule))
            .cloned()
            .collect();

        let is_optional_or_required = rules
            .iter()
            .any(|rule| matches!(rule.as_named(), Some("required" | "nullable")));

        if rules.is_empty() || is_optional_or_required {
            return rules;
        }

        std::iter::once(FieldRule::from("nullable"))
            .chain(rules)
            .collect()
    }

    pub(crate) fn entry_rules(&self, multiple: bool) -> Vec<FieldRule> {
        let mimetypes = self.mimetypes_rule.iter().filter(|_| multiple).cloned();

        self.file_rules.iter().cloned().chain(mimetypes).collect()
    }

    pub(crate) fn removable_keys(&self) -> Option<Vec<String>> {
        self.current_files.as_ref().map(|files| {
            files
                .iter()
                .filter_map(|file| file.get("key").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
    }
}

fn is_current_url(url: &str) -> bool {
    !url.is_empty() && SafeHref::is_safe_file_url(url)
}

fn url_path(url: &str) -> &str {
    let rest = match scheme_end(url) {
        Some(end) => &url[end + 1..],
        None => url,
    };

    let path = match rest.strip_prefix("//") {
        Some(authority) => authority
            .find(['/', '?', '#'])
            .map_or("", |start| &authority[start..]),
        None => rest,
    };

    path.find(['?', '#']).map_or(path, |end| &path[..end])
}

fn scheme_end(url: &str) -> Option<usize> {
    let colon = url.find(':')?;
    let scheme = &url[..colon];
    let mut characters = scheme.chars();

    let valid = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters
            .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character));

    if !valid {
        return None;
    }

    let after = &url[colon + 1..];
    let digits = after
        .find(['/', '?', '#'])
        .map_or(after, |end| &after[..end]);
    let is_port = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());

    (!is_port).then_some(colon)
}

fn php_basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');

    trimmed.rsplit('/').next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{php_basename, url_path};

    #[test]
    fn it_names_a_url_like_php_basename_of_its_parsed_path() {
        for (url, name) in [
            ("https://cdn.test/avatars/jane.jpg?v=2", "jane.jpg"),
            ("/files/a.pdf", "a.pdf"),
            ("https://cdn.test", ""),
            ("https://cdn.test/dir/", "dir"),
            ("//cdn.test/x/y.png#top", "y.png"),
            ("data:image/png;base64,AAAA", "png;base64,AAAA"),
            ("report.pdf", "report.pdf"),
            ("localhost:8080/files/a.pdf", "a.pdf"),
        ] {
            assert_eq!(php_basename(url_path(url)), name, "{url}");
        }
    }
}
