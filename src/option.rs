use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

use crate::php::keys_form_a_list;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependentOption {
    name: String,
    depends_on: String,
    allowed_values: Vec<(String, Vec<String>)>,
}

impl DependentOption {
    pub fn new<V>(
        name: impl Into<String>,
        depends_on: impl Into<String>,
        allowed_values: impl IntoIterator<Item = (impl Into<String>, V)>,
    ) -> Self
    where
        V: IntoIterator,
        V::Item: Into<String>,
    {
        let mut allowed: Vec<(String, Vec<String>)> = Vec::new();

        for (controlling_value, values) in allowed_values {
            let controlling_value = controlling_value.into();
            let values: Vec<String> = values.into_iter().map(Into::into).collect();

            match allowed
                .iter_mut()
                .find(|(existing, _)| *existing == controlling_value)
            {
                Some(entry) => entry.1 = values,
                None => allowed.push((controlling_value, values)),
            }
        }

        Self {
            name: name.into(),
            depends_on: depends_on.into(),
            allowed_values: allowed,
        }
    }

    pub fn depends_on(&self) -> &str {
        &self.depends_on
    }

    pub fn allowed_values(&self) -> &[(String, Vec<String>)] {
        &self.allowed_values
    }

    pub(crate) fn controlling_path(&self, attribute: &str) -> String {
        let suffix = format!(".{}", self.name);

        if !attribute.ends_with(&suffix) {
            return self.depends_on.clone();
        }

        let prefix = attribute
            .rfind(self.name.as_str())
            .map_or("", |position| &attribute[..position]);

        format!("{prefix}{}", self.depends_on)
    }

    pub(crate) fn allows(&self, controlling_value: &str, value: &str) -> bool {
        self.allowed_values
            .iter()
            .find(|(allowed_for, _)| allowed_for == controlling_value)
            .is_some_and(|(_, allowed)| allowed.iter().any(|allowed| allowed == value))
    }
}

impl Serialize for DependentOption {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut rule = serializer.serialize_map(Some(2))?;

        rule.serialize_entry("dependsOn", &self.depends_on)?;
        rule.serialize_entry("allowedValues", &AllowedValues(&self.allowed_values))?;
        rule.end()
    }
}

struct AllowedValues<'a>(&'a [(String, Vec<String>)]);

impl Serialize for AllowedValues<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if keys_form_a_list(self.0.iter().map(|(key, _)| key.as_str())) {
            let mut list = serializer.serialize_seq(Some(self.0.len()))?;

            for (_, values) in self.0 {
                list.serialize_element(values)?;
            }

            return list.end();
        }

        let mut map = serializer.serialize_map(Some(self.0.len()))?;

        for (key, values) in self.0 {
            map.serialize_entry(key, values)?;
        }

        map.end()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisabledOption {
    disabled_values: Vec<String>,
}

impl DisabledOption {
    pub fn new(disabled_values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            disabled_values: disabled_values.into_iter().map(Into::into).collect(),
        }
    }

    pub fn disabled_values(&self) -> &[String] {
        &self.disabled_values
    }

    pub(crate) fn disables(&self, value: &str) -> bool {
        self.disabled_values
            .iter()
            .any(|disabled| disabled == value)
    }
}

impl Serialize for DisabledOption {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut rule = serializer.serialize_map(Some(1))?;

        rule.serialize_entry("disabledValues", &self.disabled_values)?;
        rule.end()
    }
}
