use std::future::Future;
use std::net::IpAddr;

use laravel::http::{Request, UploadedFile};
use laravel::validation::ValidationError;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::condition::ConditionChain;
use crate::data;
use crate::field::{FieldState, FormField, Variant, group_radios, normalize_columns, tree_rules};
use crate::naming::{snake_case, type_basename};
use crate::php::{empty_objects_as_lists, is_scalar, php_string};
use crate::precognition::Precognition;
use crate::provider::FormSettings;
use crate::query::parse_query;
use crate::rule::FieldRule;
use crate::upload::Uploads;
use crate::validation::{definition, failure, validated_values};
use crate::{Error, Result, SCHEMA_VERSION};

pub const RESERVED_FIELD_NAMES: [&str; 44] = [
    "__remember",
    "__rememberable",
    "__restore",
    "__touched",
    "__valid",
    "cancel",
    "clearErrors",
    "data",
    "defaults",
    "delete",
    "dontRemember",
    "errors",
    "forgetError",
    "get",
    "hasErrors",
    "invalid",
    "isDirty",
    "only",
    "optimistic",
    "patch",
    "post",
    "processing",
    "progress",
    "put",
    "query",
    "recentlySuccessful",
    "reset",
    "resetAndClearErrors",
    "setError",
    "setErrors",
    "setValidationTimeout",
    "submit",
    "touch",
    "touched",
    "transform",
    "valid",
    "validate",
    "validateFiles",
    "validating",
    "validator",
    "wasSuccessful",
    "withAllErrors",
    "withPrecognition",
    "withoutFileValidation",
];

pub trait FormDefinition: Send + Sync {
    fn form(&self) -> FormConfig;

    fn id() -> String
    where
        Self: Sized,
    {
        snake_case(type_basename(std::any::type_name::<Self>()))
    }

    fn render(&self, request: &Request) -> impl Future<Output = Result<Value>> + Send
    where
        Self: Sized,
    {
        async move {
            let mut form = self.form();

            if form.id.is_empty() {
                form.id = Self::id();
            }

            form.render(request).await
        }
    }

    fn validate(
        &self,
        request: &Request,
    ) -> impl Future<Output = std::result::Result<Map<String, Value>, ValidationError>> + Send
    where
        Self: Sized,
    {
        async move { self.form().validate(request).await }
    }

    fn validate_with_files(
        &self,
        request: &Request,
    ) -> impl Future<Output = std::result::Result<ValidatedForm, ValidationError>> + Send
    where
        Self: Sized,
    {
        async move { self.form().validate_with_files(request).await }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ValidatedForm {
    values: Map<String, Value>,
    files: Vec<(String, UploadedFile)>,
}

impl ValidatedForm {
    pub fn values(&self) -> &Map<String, Value> {
        &self.values
    }

    pub fn into_values(self) -> Map<String, Value> {
        self.values
    }

    pub fn files(&self) -> &[(String, UploadedFile)] {
        &self.files
    }

    pub fn file(&self, path: &str) -> Option<&UploadedFile> {
        self.files
            .iter()
            .find(|(stored, _)| stored == path)
            .map(|(_, file)| file)
    }

    pub fn files_of(&self, field: &str) -> Vec<&UploadedFile> {
        self.files
            .iter()
            .filter(|(path, _)| {
                path.strip_prefix(field)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            })
            .map(|(_, file)| file)
            .collect()
    }
}

#[must_use]
#[derive(Debug, Clone)]
pub struct FormConfig {
    id: String,
    action: String,
    method: String,
    class: Value,
    data: Map<String, Value>,
    fields: Vec<FormField>,
    locale: Option<String>,
    reset_on_success: bool,
    submit_on_change: bool,
    validate_steps: bool,
    fill_from_query: Option<bool>,
    labels_as_attributes: Option<bool>,
    columns: Option<u32>,
    step_param: Option<String>,
    error_bag: Option<String>,
    fill_error: Option<String>,
}

impl Default for FormConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl FormConfig {
    pub fn new() -> Self {
        Self {
            id: String::new(),
            action: String::new(),
            method: "POST".to_owned(),
            class: Value::Array(Vec::new()),
            data: Map::new(),
            fields: Vec::new(),
            locale: None,
            reset_on_success: false,
            submit_on_change: false,
            validate_steps: false,
            fill_from_query: None,
            labels_as_attributes: None,
            columns: None,
            step_param: None,
            error_bag: None,
            fill_error: None,
        }
    }

    pub fn make(fields: impl IntoIterator<Item = impl Into<FormField>>) -> Self {
        Self::new().fields(fields)
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = action.into();
        self
    }

    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = method.into();
        self
    }

    pub fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Value::String(class.into());
        self
    }

    pub fn classes(mut self, classes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.class = Value::Array(
            classes
                .into_iter()
                .map(|class| Value::String(class.into()))
                .collect(),
        );
        self
    }

    pub fn fill(mut self, data: impl Serialize) -> Self {
        match serde_json::to_value(data) {
            Ok(Value::Object(data)) => self.data = data,
            Ok(Value::Null) => self.data = Map::new(),
            Ok(other) => {
                self.fill_error = Some(format!(
                    "the form data must serialize to a map, not {other}"
                ));
            }
            Err(error) => {
                self.fill_error = Some(format!("the form data did not serialize: {error}"))
            }
        }

        self
    }

    pub fn field(mut self, field: impl Into<FormField>) -> Self {
        self.fields.push(field.into());
        self
    }

    pub fn fields(mut self, fields: impl IntoIterator<Item = impl Into<FormField>>) -> Self {
        self.fields.extend(fields.into_iter().map(Into::into));
        self
    }

    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    pub fn reset_on_success(mut self, reset: bool) -> Self {
        self.reset_on_success = reset;
        self
    }

    pub fn submit_on_change(mut self, submit: bool) -> Self {
        self.submit_on_change = submit;
        self
    }

    pub fn validate_steps(mut self, validate: bool) -> Self {
        self.validate_steps = validate;
        self
    }

    pub fn fill_from_query(mut self, fill: bool) -> Self {
        self.fill_from_query = Some(fill);
        self
    }

    pub fn labels_as_attributes(mut self, labels: bool) -> Self {
        self.labels_as_attributes = Some(labels);
        self
    }

    pub fn columns(mut self, columns: u32) -> Self {
        self.columns = Some(normalize_columns(columns));
        self
    }

    pub fn step_param(mut self, param: impl Into<String>) -> Self {
        self.step_param = Some(param.into()).filter(|param| !param.is_empty());
        self
    }

    pub fn error_bag(mut self, bag: impl Into<String>) -> Self {
        self.error_bag = Some(bag.into()).filter(|bag| !bag.is_empty());
        self
    }

    pub fn get_id(&self) -> &str {
        &self.id
    }

    pub fn get_method(&self) -> &str {
        &self.method
    }

    pub fn get_error_bag(&self) -> Option<&str> {
        self.error_bag.as_deref()
    }

    pub fn get_labels_as_attributes(&self) -> Option<bool> {
        self.labels_as_attributes
    }

    pub fn get_fields(&self) -> &[FormField] {
        &self.fields
    }

    pub fn get_rules(&self, settings: &FormSettings) -> Result<Vec<(String, Vec<FieldRule>)>> {
        self.guard_against_field_problems(settings)?;

        let fields = self.top_level_states();
        let chain = ConditionChain::apply(&fields);

        Ok(tree_rules(&fields, &chain, settings, ""))
    }

    pub fn get_attributes(&self, settings: &FormSettings) -> Vec<(String, String)> {
        let uses_labels = self
            .labels_as_attributes
            .unwrap_or_else(|| settings.labels_as_attributes());

        let mut attributes = Vec::new();

        attributes_of(
            self.value_states(),
            "",
            uses_labels,
            settings,
            &mut attributes,
        );

        attributes
    }

    pub async fn validate(
        &self,
        request: &Request,
    ) -> std::result::Result<Map<String, Value>, ValidationError> {
        self.validate_with_files(request)
            .await
            .map(ValidatedForm::into_values)
    }

    pub async fn validate_with_files(
        &self,
        request: &Request,
    ) -> std::result::Result<ValidatedForm, ValidationError> {
        let input: Map<String, Value> = request.parse().map_err(ValidationError::Failed)?;
        let settings = FormSettings::current().await;
        let precognition = Precognition::of(request);
        let uploads = Uploads::collect(request, self.file_patterns()).await?;
        let client_ip = Some(request.ip()).filter(|ip| !ip.is_unspecified());
        let result = self
            .validate_only(
                &input,
                &settings,
                |name| {
                    precognition
                        .as_ref()
                        .is_none_or(|precognition| precognition.validates(name))
                },
                &uploads,
                client_ip,
            )
            .await;

        let result = match (result, &self.error_bag) {
            (Err(ValidationError::Invalid(errors)), Some(bag)) => {
                Err(ValidationError::Invalid(errors.for_form(bag.clone())))
            }
            (result, _) => result,
        };

        if precognition.is_none() {
            return result;
        }

        match result {
            Ok(_) => Err(ValidationError::Failed(Precognition::success())),
            Err(ValidationError::Invalid(errors)) => {
                Err(ValidationError::Failed(Precognition::invalid(errors)))
            }
            Err(failed) => Err(failed),
        }
    }

    pub fn removal_requested(&self, field: &str, input: &Map<String, Value>) -> bool {
        self.value_states()
            .filter(|state| state.name == field)
            .any(|state| {
                let Some(flag) = state.remove_flag.as_deref() else {
                    return false;
                };

                match state.removable_keys() {
                    Some(keys) => !removed_keys(&keys, data::get(input, flag)).is_empty(),
                    None => data::get(input, flag).is_some_and(requests_removal),
                }
            })
    }

    pub fn removed_keys(&self, field: &str, input: &Map<String, Value>) -> Vec<String> {
        self.value_states()
            .filter(|state| state.name == field)
            .find_map(|state| {
                let flag = state.remove_flag.as_deref()?;
                let keys = state.removable_keys()?;

                Some(removed_keys(&keys, data::get(input, flag)))
            })
            .unwrap_or_default()
    }

    pub async fn validate_input(
        &self,
        input: &Map<String, Value>,
        settings: &FormSettings,
    ) -> std::result::Result<Map<String, Value>, ValidationError> {
        self.validate_only(input, settings, |_| true, &Uploads::default(), None)
            .await
            .map(ValidatedForm::into_values)
    }

    async fn validate_only(
        &self,
        input: &Map<String, Value>,
        settings: &FormSettings,
        validates: impl Fn(&str) -> bool,
        uploads: &Uploads,
        client_ip: Option<IpAddr>,
    ) -> std::result::Result<ValidatedForm, ValidationError> {
        if self.has_date_fields() {
            definition(settings.check())?;
        }

        let rules = definition(self.get_rules(settings))?;
        let mut prepared = self.prepared_input(input);

        uploads.place(&mut prepared);

        let mut values = validated_values(
            rules,
            &self.get_attributes(settings),
            prepared,
            settings,
            validates,
            uploads,
            client_ip,
        )
        .await?;
        let files = uploads.take(&mut values);

        for field in self.value_states() {
            if let Some(value) = values.get_mut(&field.name) {
                *value = field
                    .normalize_value(std::mem::take(value), settings)
                    .map_err(|problem| failure(Error::Definition(problem)))?;
            }
        }

        Ok(ValidatedForm { values, files })
    }

    fn file_patterns(&self) -> Vec<Vec<String>> {
        let mut patterns = Vec::new();

        for field in self.value_states() {
            field.collect_file_patterns(&[], &mut patterns);
        }

        patterns
    }

    fn prepared_input(&self, input: &Map<String, Value>) -> Map<String, Value> {
        let mut prepared = input.clone();

        for field in self.value_states() {
            let Some(prepared_value) =
                data::get(&prepared, &field.name).and_then(|value| field.prepare_value(value))
            else {
                continue;
            };

            data::set(&mut prepared, &field.name, prepared_value);
        }

        prepared
    }

    pub async fn render(&self, request: &Request) -> Result<Value> {
        let settings = FormSettings::current().await;

        self.props(&settings, request.uri().query().unwrap_or_default())
    }

    pub fn props(&self, settings: &FormSettings, query: &str) -> Result<Value> {
        if let Some(problem) = &self.fill_error {
            return Err(Error::Definition(problem.clone()));
        }

        if self.has_date_fields() {
            settings.check()?;
        }

        self.guard_against_problems(settings)?;

        let mut props = Map::new();

        props.insert("schemaVersion".to_owned(), SCHEMA_VERSION.into());
        props.insert("id".to_owned(), self.id.clone().into());
        props.insert("action".to_owned(), self.action.clone().into());
        props.insert("defaults".to_owned(), Value::Object(self.defaults(query)));
        let fields = self.top_level_states();
        let chain = ConditionChain::apply(&fields);

        props.insert(
            "fields".to_owned(),
            Value::Array(group_radios(
                fields
                    .iter()
                    .map(|field| field.schema(settings, &chain))
                    .collect(),
            )),
        );
        props.insert("formClass".to_owned(), self.class.clone());
        props.insert("method".to_owned(), self.method.clone().into());
        props.insert(
            "theme".to_owned(),
            empty_objects_as_lists(&Value::Object(settings.theme().clone())),
        );
        props.insert(
            "locale".to_owned(),
            self.locale
                .clone()
                .unwrap_or_else(|| settings.locale().to_owned())
                .into(),
        );
        props.insert("resetOnSuccess".to_owned(), self.reset_on_success.into());
        props.insert("submitOnChange".to_owned(), self.submit_on_change.into());
        props.insert("validateSteps".to_owned(), self.validate_steps.into());

        if let Some(step_param) = &self.step_param {
            props.insert("stepParam".to_owned(), step_param.clone().into());
        }

        if let Some(error_bag) = &self.error_bag {
            props.insert("errorBag".to_owned(), error_bag.clone().into());
        }

        if let Some(columns) = self.columns {
            props.insert("columns".to_owned(), columns.into());
        }

        Ok(Value::Object(props))
    }

    fn has_date_fields(&self) -> bool {
        self.field_states().into_iter().any(FieldState::uses_dates)
    }

    fn top_level_states(&self) -> Vec<&FieldState> {
        self.fields.iter().map(|field| &field.state).collect()
    }

    fn field_states(&self) -> Vec<&FieldState> {
        let mut states = Vec::new();

        for field in &self.fields {
            field.state.collect_states(&mut states);
        }

        states
    }

    fn value_states(&self) -> impl Iterator<Item = &FieldState> {
        self.field_states()
            .into_iter()
            .filter(|field| field.submits_value())
    }

    fn every_state(&self) -> Vec<&FieldState> {
        let mut states = Vec::new();

        for field in &self.fields {
            field.state.collect_every_state(&mut states);
        }

        states
    }

    fn guard_against_field_problems(&self, settings: &FormSettings) -> Result<()> {
        match self
            .every_state()
            .into_iter()
            .find_map(|field| field.definition_problem(settings))
        {
            Some(problem) => Err(Error::Definition(problem)),
            None => Ok(()),
        }
    }

    fn guard_against_problems(&self, settings: &FormSettings) -> Result<()> {
        self.guard_against_field_problems(settings)?;

        if let Some(problem) = self.every_state().into_iter().find_map(FieldState::problem) {
            return Err(Error::Definition(problem));
        }

        for field in self.field_states() {
            let name = field.name.as_str();

            if !field.submits_value() {
                continue;
            }

            if RESERVED_FIELD_NAMES.contains(&name) {
                return Err(Error::Definition(format!(
                    "the field \"{name}\" uses a name the Inertia form (useForm) reserves for a property or method of its own. The renderer keeps every value on that form, so the field would show and send that property instead of its value. Rename the field, for example to \"{name}_value\", and map it in your controller"
                )));
            }

            if let Some(flag) = field
                .remove_flag
                .as_deref()
                .filter(|flag| RESERVED_FIELD_NAMES.contains(flag))
            {
                return Err(Error::Definition(format!(
                    "the remove flag \"{flag}\" of field \"{name}\" uses a name the Inertia form (useForm) reserves for a property or method of its own. Pass another flag name to remove_flag()"
                )));
            }
        }

        Ok(())
    }

    fn defaults(&self, query: &str) -> Map<String, Value> {
        let mut defaults: Map<String, Value> = self
            .data
            .iter()
            .map(|(key, value)| (key.clone(), empty_objects_as_lists(value)))
            .collect();

        for (name, value) in self
            .nested_values()
            .into_iter()
            .chain(self.query_values(query))
        {
            defaults.insert(name, empty_objects_as_lists(&value));
        }

        defaults
    }

    fn nested_values(&self) -> Vec<(String, Value)> {
        self.value_states()
            .map(|field| field.name.as_str())
            .filter(|name| name.contains('.') && !self.data.contains_key(*name))
            .filter_map(|name| {
                data::get(&self.data, name).map(|value| (name.to_owned(), value.clone()))
            })
            .collect()
    }

    fn query_values(&self, query: &str) -> Vec<(String, Value)> {
        let fills = self
            .fill_from_query
            .unwrap_or_else(|| self.method.eq_ignore_ascii_case("GET"));

        if !fills {
            return Vec::new();
        }

        let query = parse_query(query);

        self.value_states()
            .filter_map(|field| {
                query
                    .get(&field.name)
                    .map(|value| (field.name.clone(), value.clone()))
            })
            .collect()
    }
}

fn attributes_of<'a>(
    fields: impl IntoIterator<Item = &'a FieldState>,
    prefix: &str,
    uses_labels: bool,
    settings: &FormSettings,
    attributes: &mut Vec<(String, String)>,
) {
    for field in fields {
        if let Some(label) = field.validation_label().filter(|_| uses_labels)
            && !field.name.is_empty()
        {
            upsert(
                attributes,
                format!("{prefix}{}", field.name),
                label.to_owned(),
            );
        }

        for (name, label) in field.extra_attributes(settings) {
            upsert(attributes, format!("{prefix}{name}"), label);
        }

        let Variant::Repeater(repeater) = &field.variant else {
            continue;
        };

        if field.name.is_empty() {
            continue;
        }

        attributes_of(
            repeater.value_states(),
            &format!("{prefix}{}.*.", field.name),
            uses_labels,
            settings,
            attributes,
        );
    }
}

fn removed_keys(keys: &[String], requested: Option<&Value>) -> Vec<String> {
    let requested: Vec<String> = match requested {
        Some(Value::Array(items)) => items.iter().map(scalar_key).collect(),
        Some(Value::Object(items)) => items.values().map(scalar_key).collect(),
        _ => return Vec::new(),
    };

    keys.iter()
        .filter(|key| requested.contains(key))
        .cloned()
        .collect()
}

fn scalar_key(value: &Value) -> String {
    if !is_scalar(value) {
        return String::new();
    }

    php_string(value)
}

fn requests_removal(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_i64() == Some(1),
        Value::String(text) => ["1", "true", "on", "yes"]
            .iter()
            .any(|accepted| text.trim().eq_ignore_ascii_case(accepted)),
        _ => false,
    }
}

pub(crate) fn upsert<T>(entries: &mut Vec<(String, T)>, name: String, value: T) {
    match entries.iter_mut().find(|(existing, _)| *existing == name) {
        Some(entry) => entry.1 = value,
        None => entries.push((name, value)),
    }
}
