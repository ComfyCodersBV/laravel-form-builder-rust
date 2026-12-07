mod button;
mod check;
mod choice;
mod date;
mod display;
mod file;
mod key_value;
mod money;
mod number;
mod plain;
mod radio;
mod recaptcha;
mod repeater;
mod section;
mod select;
mod tags;
mod text;
mod time;
mod translatable;
mod wysiwyg;

use std::marker::PhantomData;

use serde_json::{Map, Value};

use crate::condition::{ConditionChain, Visibility};
use crate::form::upsert;
use crate::html::escape;
use crate::php::{empty_objects_as_lists, truthy};
use crate::provider::FormSettings;
use crate::rule::{FieldRule, presence_first};
use crate::translations::field_translation;
use button::ButtonOptions;
use date::DateOptions;
use file::FileOptions;
use key_value::add_masked_key_pattern;
use money::{MoneyOptions, normalize_money};
use radio::radio_schema;
use recaptcha::RecaptchaOptions;
use repeater::RepeaterOptions;
use section::SectionOptions;
use select::SelectOptions;
use tags::{TagsOptions, normalize_tags};
use time::{add_time_defaults, time_rules};
use translatable::TranslatableOptions;
use wysiwyg::WysiwygOptions;

pub use button::Clickable;
pub use check::Checkable;
pub use choice::{Choice, Inline};
pub use date::DatePicker;
pub(crate) use date::picker_timezone;
pub use file::{CurrentFile, Upload};
pub use number::NumberValue;
pub(crate) use radio::group_radios;
pub use section::Container;
pub(crate) use tags::split_tags;
pub use text::{Autocomplete, TextInput, Textfield};

const MAX_COLUMNS: u32 = 12;
const MAX_COLUMNS_BEFORE_FULL_GRID: u32 = 6;

const VUE_DIRECTIVE_PREFIXES: [&str; 4] = ["@", ":", "v-on:", "v-bind:"];
const COLUMN_WIDTH_UNITS: [&str; 5] = ["px", "rem", "em", "ch", "%"];

pub mod kind {
    pub struct Button;
    pub struct Checkbox;
    pub struct Checkboxes;
    pub struct Color;
    pub struct Date;
    pub struct DateTime;
    pub struct DeleteButton;
    pub struct Display;
    pub struct Email;
    pub struct File;
    pub struct Files;
    pub struct Hidden;
    pub struct KeyValue;
    pub struct Money;
    pub struct Number;
    pub struct Password;
    pub struct Radio;
    pub struct Recaptcha;
    pub struct Repeater;
    pub struct Section;
    pub struct Select;
    pub struct Step;
    pub struct Submit;
    pub struct Tags;
    pub struct Text;
    pub struct Textarea;
    pub struct Time;
    pub struct Toggle;
    pub struct Translatable;
    pub struct Wysiwyg;
}

#[must_use]
#[derive(Debug, Clone)]
pub struct Field<K> {
    pub(crate) state: FieldState,
    kind: PhantomData<fn() -> K>,
}

#[derive(Debug, Clone)]
pub struct FormField {
    pub(crate) state: FieldState,
}

impl<K> From<Field<K>> for FormField {
    fn from(field: Field<K>) -> Self {
        Self { state: field.state }
    }
}

impl FormField {
    pub fn name(&self) -> &str {
        &self.state.name
    }

    pub fn to_schema(&self, settings: &FormSettings) -> Map<String, Value> {
        self.state.schema(settings, &ConditionChain::default())
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) enum Variant {
    #[default]
    Plain,
    Select(Box<SelectOptions>),
    Radio,
    Tags(TagsOptions),
    KeyValue,
    Display,
    Money(MoneyOptions),
    Wysiwyg(WysiwygOptions),
    Translatable(Box<TranslatableOptions>),
    Section(SectionOptions),
    File(FileOptions),
    Repeater(RepeaterOptions),
    Button(Box<ButtonOptions>),
    Recaptcha(RecaptchaOptions),
}

#[derive(Debug, Clone)]
pub(crate) struct FieldState {
    pub(crate) field_type: &'static str,
    pub(crate) name: String,
    pub(crate) label: Option<String>,
    pub(crate) condition: Option<String>,
    pub(crate) visible_when: Option<Visibility>,
    pub(crate) rules: Vec<FieldRule>,
    pub(crate) attributes: Map<String, Value>,
    pub(crate) default: Value,
    pub(crate) mark_required: Option<bool>,
    pub(crate) remove_flag: Option<String>,
    pub(crate) step_labels: bool,
    pub(crate) date: Option<Box<DateOptions>>,
    pub(crate) time_picker: bool,
    pub(crate) variant: Variant,
    pub(crate) problems: Vec<String>,
}

impl<K> Field<K> {
    pub(crate) fn of_type(field_type: &'static str, name: impl Into<String>) -> Self {
        Self {
            state: FieldState {
                field_type,
                name: name.into(),
                label: None,
                condition: None,
                visible_when: None,
                rules: Vec::new(),
                attributes: Map::new(),
                default: Value::Null,
                mark_required: None,
                remove_flag: None,
                step_labels: false,
                date: None,
                time_picker: false,
                variant: Variant::Plain,
                problems: Vec::new(),
            },
            kind: PhantomData,
        }
    }

    pub fn name(&self) -> &str {
        &self.state.name
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        if let Variant::Button(button) = &mut self.state.variant {
            button.label_html = None;
        }

        self.state.label = Some(label.into());
        self
    }

    pub fn hide_label(mut self, hidden: bool) -> Self {
        if hidden {
            return self.attribute("hideLabel", true);
        }

        self.state.attributes.shift_remove("hideLabel");
        self
    }

    pub fn placeholder(self, placeholder: impl Into<String>) -> Self {
        self.attribute("placeholder", placeholder.into())
    }

    pub fn help(mut self, text: impl AsRef<str>) -> Self {
        self.state.attributes.shift_remove("helpText");
        self.attribute("help", escape(text.as_ref()))
    }

    pub fn help_html(mut self, html: impl Into<String>) -> Self {
        self.state.attributes.shift_remove("helpText");
        self.attribute("help", html.into())
    }

    pub fn help_text(self, text: impl Into<String>) -> Self {
        let text = text.into();

        self.attribute("help", escape(&text))
            .attribute("helpText", text)
    }

    pub fn condition(mut self, expression: impl Into<String>) -> Self {
        self.state.condition = Some(expression.into());
        self.state.visible_when = None;
        self
    }

    pub fn when(mut self, field: impl Into<String>, value: impl Into<Value>) -> Self {
        let field = field.into();

        if field.trim().is_empty() {
            let problem = format!(
                "the field \"{}\" depends on a field without a name. Pass the name of the field it depends on, for example .when(\"action\", \"rebook\")",
                self.state.name
            );
            self.state.problems.push(problem);

            return self;
        }

        match Visibility::new(field, value.into()) {
            Ok(visibility) => {
                self.state.visible_when = Some(visibility);
                self.state.condition = None;
            }
            Err(problem) => self.state.problems.push(problem),
        }

        self
    }

    pub fn default(mut self, value: impl Into<Value>) -> Self {
        self.state.default = match value.into() {
            Value::Null => Value::String(String::new()),
            value => value,
        };
        self
    }

    pub fn disabled(self, disabled: bool) -> Self {
        if !disabled {
            return self;
        }

        self.attribute("disabled", true)
    }

    pub fn readonly(self, readonly: bool) -> Self {
        if !readonly {
            return self;
        }

        self.attribute("readonly", true)
    }

    pub fn required(mut self, required: bool) -> Self {
        if let Variant::Translatable(translatable) = &mut self.state.variant {
            translatable.required = required;
            return self;
        }

        if required {
            self.state.rules.push(FieldRule::from("required"));
        }

        self
    }

    pub fn rules(mut self, rules: impl IntoIterator<Item = impl Into<FieldRule>>) -> Self {
        let mut merged: Vec<FieldRule> = Vec::new();

        for rule in rules
            .into_iter()
            .map(Into::into)
            .chain(std::mem::take(&mut self.state.rules))
        {
            if !merged.contains(&rule) {
                merged.push(rule);
            }
        }

        self.state.rules = merged;
        self
    }

    pub fn mark_required(mut self, mark: impl Into<Option<bool>>) -> Self {
        self.state.mark_required = mark.into();
        self
    }

    pub fn class(self, class_name: impl Into<String>) -> Self {
        self.wrapper_class(class_name)
    }

    pub fn wrapper_class(self, class_name: impl Into<String>) -> Self {
        self.attribute("className", class_name.into())
    }

    pub fn input_class(self, class_name: impl Into<String>) -> Self {
        self.attribute("inputClassName", class_name.into())
    }

    pub fn column_span(self, span: u32) -> Self {
        self.attribute("columnSpan", span.clamp(1, MAX_COLUMNS))
    }

    pub fn column_span_full(self) -> Self {
        self.attribute("columnSpan", "full")
    }

    pub fn column_width(mut self, width: impl Into<String>) -> Self {
        let width = width.into();

        if !is_css_length(&width) {
            let problem = format!(
                "the column width \"{width}\" on field \"{}\" is not a CSS length. Use a number with px, rem, em, ch or %, for example \"8rem\"",
                self.state.name
            );
            self.state.problems.push(problem);

            return self;
        }

        self.attribute("columnWidth", width)
    }

    pub fn theme(
        mut self,
        classes: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        let mut theme = match self.state.attributes.get("theme") {
            Some(Value::Object(theme)) => theme.clone(),
            _ => Map::new(),
        };

        for (key, value) in classes {
            theme.insert(key.into(), Value::String(value.into()));
        }

        self.state
            .attributes
            .insert("theme".to_owned(), Value::Object(theme));
        self
    }

    pub fn attributes(
        mut self,
        attributes: impl IntoIterator<Item = (impl Into<String>, impl Into<Value>)>,
    ) -> Self {
        for (key, value) in attributes {
            let key = key.into();

            if VUE_DIRECTIVE_PREFIXES
                .iter()
                .any(|prefix| key.starts_with(prefix))
            {
                let name = &self.state.name;
                self.state.problems.push(format!(
                    "the attribute \"{key}\" on field \"{name}\" is a Vue directive. Event listeners and bindings cannot come from the server: the schema is JSON and the renderer would set it as a plain HTML attribute. Attach them in Vue through fieldOverrides instead, for example :field-overrides=\"{{ '{name}': {{ onClick: () => preview() }} }}\""
                ));
                continue;
            }

            self.state.attributes.insert(key, value.into());
        }

        self
    }

    pub(crate) fn attribute(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.state.attributes.insert(key.to_owned(), value.into());
        self
    }
}

impl FieldState {
    fn marks_required(&self, settings: &FormSettings) -> bool {
        if self.children().is_some() {
            return self.mark_required.unwrap_or(false);
        }

        if !self.submits_value() {
            return false;
        }

        if let Some(mark) = self.mark_required {
            return mark;
        }

        if matches!(self.variant, Variant::Recaptcha(_)) {
            return false;
        }

        if !settings.required_indicator() {
            return false;
        }

        if let Variant::Translatable(translatable) = &self.variant {
            return !translatable.required_locales(settings).is_empty();
        }

        self.rules
            .iter()
            .any(|rule| rule.as_named() == Some("required"))
    }

    pub(crate) fn schema(
        &self,
        settings: &FormSettings,
        chain: &ConditionChain,
    ) -> Map<String, Value> {
        let inherited = chain.inherited(self);
        let mut schema = Map::new();

        schema.insert("condition".to_owned(), self.schema_condition(inherited));

        if let Some(visibility) = &self.visible_when {
            let mut when = visibility.to_value();

            if !inherited.is_empty() {
                when.insert(
                    "also".to_owned(),
                    Value::Array(
                        inherited
                            .iter()
                            .map(|condition| Value::Object(condition.to_value()))
                            .collect(),
                    ),
                );
            }

            schema.insert("when".to_owned(), Value::Object(when));
        }

        schema.insert("default".to_owned(), empty_objects_as_lists(&self.default));
        schema.insert("label".to_owned(), self.label.clone().into());
        schema.insert("name".to_owned(), self.schema_name());
        let rules = self.field_rules(settings);

        schema.insert(
            "rules".to_owned(),
            presence_first(&rules)
                .into_iter()
                .filter_map(FieldRule::as_named)
                .collect::<Vec<_>>()
                .into(),
        );
        schema.insert("type".to_owned(), Value::String(self.field_type.to_owned()));

        if self.marks_required(settings) {
            schema.insert("markRequired".to_owned(), Value::Bool(true));
        }

        for (key, value) in &self.schema_attributes(settings, &rules) {
            schema.insert(key.clone(), empty_objects_as_lists(value));
        }

        if let Some(flag) = &self.remove_flag {
            schema.insert("removeFlag".to_owned(), Value::String(flag.clone()));
        }

        if let Some(options) = &self.date {
            options.extend_schema(&mut schema, &self.attributes, settings);
        }

        match &self.variant {
            Variant::Select(select) => select.extend_schema(&mut schema, &self.attributes),
            Variant::Radio => radio_schema(&mut schema),
            Variant::Money(money) => money.extend_schema(&mut schema, settings),
            Variant::Wysiwyg(wysiwyg) => wysiwyg.extend_schema(&mut schema, settings),
            Variant::Translatable(translatable) => {
                translatable.extend_schema(&mut schema, settings);
            }
            Variant::Section(section) => {
                let fields = section
                    .children
                    .iter()
                    .map(|child| child.state.schema(settings, chain))
                    .collect();

                schema.insert("fields".to_owned(), Value::Array(group_radios(fields)));
            }
            Variant::Repeater(repeater) => {
                let states = repeater.states();
                let row_chain = ConditionChain::apply(&states);
                let fields = states
                    .iter()
                    .map(|child| Value::Object(child.schema(settings, &row_chain)))
                    .collect();

                schema.insert("fields".to_owned(), Value::Array(fields));
            }
            Variant::Button(button) => {
                button.extend_schema(&mut schema, self.label.as_deref(), settings);
            }
            Variant::Recaptcha(recaptcha) => recaptcha.extend_schema(&mut schema, settings),
            _ => {}
        }

        schema
    }

    fn schema_name(&self) -> Value {
        let unnamed = self.children().is_some() || matches!(self.variant, Variant::Button(_));

        if unnamed && self.name.is_empty() {
            return Value::Null;
        }

        Value::String(self.name.clone())
    }

    pub(crate) fn children(&self) -> Option<&[FormField]> {
        match &self.variant {
            Variant::Section(section) => Some(&section.children),
            _ => None,
        }
    }

    pub(crate) fn collect_states<'a>(&'a self, states: &mut Vec<&'a FieldState>) {
        states.push(self);

        for child in self.children().unwrap_or_default() {
            child.state.collect_states(states);
        }
    }

    pub(crate) fn collect_every_state<'a>(&'a self, states: &mut Vec<&'a FieldState>) {
        states.push(self);

        let nested = match &self.variant {
            Variant::Section(section) => section.children.as_slice(),
            Variant::Repeater(repeater) => repeater.children.as_slice(),
            _ => &[],
        };

        for child in nested {
            child.state.collect_every_state(states);
        }
    }
}

impl FieldState {
    pub(crate) fn collect_file_patterns(&self, scope: &[String], patterns: &mut Vec<Vec<String>>) {
        if self.name.is_empty() {
            return;
        }

        let mut path = scope.to_vec();
        path.extend(self.name.split('.').map(str::to_owned));

        match &self.variant {
            Variant::File(_) => {
                if self.attributes.get("multiple").is_some_and(truthy) {
                    path.push("*".to_owned());
                }

                patterns.push(path);
            }
            Variant::Repeater(repeater) => {
                path.push("*".to_owned());

                for child in repeater.value_states() {
                    child.collect_file_patterns(&path, patterns);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn removable_keys(&self) -> Option<Vec<String>> {
        match &self.variant {
            Variant::File(file) => file.removable_keys(),
            _ => None,
        }
    }

    pub(crate) fn submits_value(&self) -> bool {
        !matches!(self.variant, Variant::Display | Variant::Section(_))
    }

    pub(crate) fn field_rules(&self, settings: &FormSettings) -> Vec<FieldRule> {
        if !self.submits_value() {
            return Vec::new();
        }

        if self.time_picker {
            return time_rules(&self.rules);
        }

        match &self.variant {
            Variant::Select(select) => {
                return self
                    .rules
                    .iter()
                    .cloned()
                    .chain(select.extra_rules(&self.name, &self.attributes))
                    .collect();
            }
            Variant::Tags(tags) => return tags.rules(&self.rules),
            Variant::Money(money) => return money.rules(&self.rules, settings),
            Variant::Translatable(translatable) => return translatable.rules(&self.rules),
            Variant::File(file) => return file.rules(&self.rules, self.is_multiple()),
            Variant::Recaptcha(recaptcha) => return recaptcha.rules(settings),
            Variant::Repeater(_) => {
                return self
                    .rules
                    .iter()
                    .cloned()
                    .chain(self.count_rules())
                    .collect();
            }
            _ => {}
        }

        let Some(options) = &self.date else {
            return self.rules.clone();
        };

        self.rules
            .iter()
            .cloned()
            .chain(options.extra_rules(&self.attributes, settings, &self.name))
            .collect()
    }

    fn is_multiple(&self) -> bool {
        self.attributes.get("multiple") == Some(&Value::Bool(true))
    }

    fn count_rules(&self) -> Vec<FieldRule> {
        ["min", "max"]
            .into_iter()
            .filter_map(|bound| {
                let value = self.attributes.get(bound)?;

                Some(FieldRule::from(format!("{bound}:{value}")))
            })
            .collect()
    }

    pub(crate) fn normalize_value(
        &self,
        value: Value,
        settings: &FormSettings,
    ) -> Result<Value, String> {
        match &self.variant {
            Variant::Repeater(repeater) => return repeater.normalize_rows(value, settings),
            Variant::Tags(_) => return Ok(normalize_tags(value)),
            Variant::Money(_) => return normalize_money(value),
            Variant::Translatable(translatable) => return translatable.normalize(value, settings),
            _ => {}
        }

        match &self.date {
            Some(options) => options.normalize(value, &self.attributes, settings),
            None => Ok(value),
        }
    }

    pub(crate) fn prepare_value(&self, value: &Value) -> Option<Value> {
        match (&self.variant, value) {
            (Variant::Tags(_), Value::String(_)) => Some(split_tags(value.clone())),
            (Variant::Repeater(repeater), _) => repeater.prepare_rows(value),
            (_, Value::String(text)) if self.uppercases() => {
                Some(Value::String(text.to_uppercase()))
            }
            _ => None,
        }
    }

    pub(crate) fn validation_label(&self) -> Option<&str> {
        if matches!(self.variant, Variant::Radio) && self.attributes.contains_key("value") {
            return None;
        }

        self.label.as_deref().filter(|label| !label.is_empty())
    }

    pub(crate) fn extra_attributes(&self, settings: &FormSettings) -> Vec<(String, String)> {
        if let Variant::Translatable(translatable) = &self.variant {
            return translatable.attributes(&self.name, self.label.as_deref(), settings);
        }

        if !matches!(self.variant, Variant::Tags(_)) || self.name.is_empty() {
            return Vec::new();
        }

        let Some(label) = self.label.as_ref().filter(|label| !label.is_empty()) else {
            return Vec::new();
        };

        vec![(format!("{}.*", self.name), label.clone())]
    }

    pub(crate) fn uses_dates(&self) -> bool {
        if let Variant::Translatable(translatable) = &self.variant {
            return translatable.inner().is_some_and(FieldState::uses_dates);
        }

        if let Variant::Repeater(repeater) = &self.variant {
            return repeater
                .value_states()
                .into_iter()
                .any(FieldState::uses_dates);
        }

        self.date.is_some() || self.time_picker
    }

    pub(crate) fn problem(&self) -> Option<String> {
        match &self.variant {
            Variant::Select(select) => select.problem(&self.name, &self.attributes),
            Variant::Button(button) => button.problem(&self.name),
            Variant::Translatable(translatable) => {
                translatable.inner().and_then(FieldState::problem)
            }
            _ => None,
        }
    }

    pub(crate) fn definition_problem(&self, settings: &FormSettings) -> Option<String> {
        if let Some(problem) = self.problems.first() {
            return Some(problem.clone());
        }

        match &self.variant {
            Variant::Wysiwyg(wysiwyg) => wysiwyg.problem(&self.name, settings),
            Variant::Money(money) => money.problem(&self.name, settings),
            Variant::Translatable(translatable) => translatable
                .inner()
                .and_then(|inner| inner.definition_problem(settings)),
            _ => None,
        }
    }

    pub(crate) fn validation_rules(
        &self,
        chain: &ConditionChain,
        settings: &FormSettings,
        scope: &str,
    ) -> Vec<(String, Vec<FieldRule>)> {
        let mut rules = Vec::new();

        if let Some(children) = self.children() {
            let states: Vec<&FieldState> = children.iter().map(|child| &child.state).collect();

            return self.with_exclusions(tree_rules(&states, chain, settings, scope), chain, scope);
        }

        if !self.submits_value() {
            return rules;
        }

        if !self.name.is_empty() {
            rules.push((self.name.clone(), self.field_rules(settings)));
        }

        if let Some(flag) = &self.remove_flag {
            rules.extend(self.remove_flag_rules(flag));
        }

        if let Variant::File(file) = &self.variant
            && !self.name.is_empty()
        {
            let entry_rules = file.entry_rules(self.is_multiple());

            if !entry_rules.is_empty() {
                rules.push((format!("{}.*", self.name), entry_rules));
            }
        }

        if let Variant::Repeater(repeater) = &self.variant
            && !self.name.is_empty()
        {
            rules.extend(self.row_rules(repeater, settings, scope));
        }

        if let Variant::Tags(tags) = &self.variant
            && !self.name.is_empty()
        {
            rules.push((format!("{}.*", self.name), tags.entry_rules()));
        }

        if let Variant::Translatable(translatable) = &self.variant {
            rules.extend(translatable.nested_rules(&self.name, settings));
        }

        self.with_exclusions(rules, chain, scope)
    }

    fn remove_flag_rules(&self, flag: &str) -> Vec<(String, Vec<FieldRule>)> {
        let Some(keys) = self.removable_keys() else {
            return vec![(
                flag.to_owned(),
                vec![FieldRule::from("nullable"), FieldRule::from("boolean")],
            )];
        };

        vec![
            (
                flag.to_owned(),
                vec![FieldRule::from("nullable"), FieldRule::from("array")],
            ),
            (
                format!("{flag}.*"),
                vec![FieldRule::from("string"), FieldRule::In(keys)],
            ),
        ]
    }

    fn row_rules(
        &self,
        repeater: &RepeaterOptions,
        settings: &FormSettings,
        scope: &str,
    ) -> Vec<(String, Vec<FieldRule>)> {
        let states = repeater.states();
        let row_chain = ConditionChain::apply(&states);
        let row_scope = format!("{scope}{}.*.", self.name);

        tree_rules(&states, &row_chain, settings, &row_scope)
            .into_iter()
            .map(|(name, child_rules)| (format!("{}.*.{name}", self.name), child_rules))
            .collect()
    }

    fn with_exclusions(
        &self,
        rules: Vec<(String, Vec<FieldRule>)>,
        chain: &ConditionChain,
        scope: &str,
    ) -> Vec<(String, Vec<FieldRule>)> {
        let exclusions: Vec<FieldRule> = self
            .visible_when
            .iter()
            .chain(chain.inherited(self))
            .map(|visibility| {
                FieldRule::exclude_unless(
                    &format!("{scope}{}", visibility.field),
                    &visibility.values,
                )
            })
            .collect();

        rules
            .into_iter()
            .map(|(name, rules)| {
                let combined: Vec<FieldRule> = exclusions
                    .iter()
                    .cloned()
                    .chain(rules.into_iter().filter(|rule| !exclusions.contains(rule)))
                    .collect();

                (
                    name,
                    presence_first(&combined).into_iter().cloned().collect(),
                )
            })
            .collect()
    }

    fn uppercases(&self) -> bool {
        self.attributes.get("uppercase").is_some_and(truthy)
    }

    fn schema_attributes(
        &self,
        settings: &FormSettings,
        rules: &[FieldRule],
    ) -> Map<String, Value> {
        let mut attributes = self.attributes.clone();

        if self.time_picker {
            add_time_defaults(&mut attributes, rules, settings);
        }

        if self.date.is_some() {
            self.add_touch_default(&mut attributes, rules);
        }

        match &self.variant {
            Variant::Select(_) => self.add_select_defaults(&mut attributes, settings.locale()),
            Variant::KeyValue => add_masked_key_pattern(&mut attributes, settings),
            Variant::Wysiwyg(wysiwyg) => wysiwyg.add_defaults(&mut attributes, settings),
            _ => {}
        }

        if !self.step_labels {
            return attributes;
        }

        for (attribute, key) in [
            ("decrementLabel", "decrement"),
            ("incrementLabel", "increment"),
        ] {
            if !attributes.contains_key(attribute) {
                attributes.insert(
                    attribute.to_owned(),
                    Value::String(field_translation(settings.locale(), key)),
                );
            }
        }

        attributes
    }

    fn schema_condition(&self, inherited: &[Visibility]) -> Value {
        let Some(own) = &self.visible_when else {
            return self.condition.clone().into();
        };

        let expressions: Vec<String> = std::iter::once(own)
            .chain(inherited)
            .map(Visibility::expression)
            .collect();

        Value::String(expressions.join(" && "))
    }
}

pub(crate) fn tree_rules(
    states: &[&FieldState],
    chain: &ConditionChain,
    settings: &FormSettings,
    scope: &str,
) -> Vec<(String, Vec<FieldRule>)> {
    let mut rules = Vec::new();

    for state in states {
        for (name, field_rules) in state.validation_rules(chain, settings, scope) {
            upsert(&mut rules, name, field_rules);
        }
    }

    rules
}

pub(crate) fn normalize_columns(columns: u32) -> u32 {
    if columns >= MAX_COLUMNS {
        return MAX_COLUMNS;
    }

    columns.clamp(1, MAX_COLUMNS_BEFORE_FULL_GRID)
}

fn is_css_length(width: &str) -> bool {
    let Some(number) = COLUMN_WIDTH_UNITS
        .iter()
        .find_map(|unit| width.strip_suffix(unit))
    else {
        return false;
    };

    let (whole, fraction) = number.split_once('.').unwrap_or((number, "0"));

    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());

    digits(whole) && digits(fraction)
}

#[cfg(test)]
mod tests {
    use super::is_css_length;

    #[test]
    fn it_accepts_only_css_lengths_as_column_width() {
        for width in ["8rem", "120px", "12.5%", "40ch", "1.25em"] {
            assert!(is_css_length(width), "{width} should be a CSS length");
        }

        for width in [
            "8", "rem", "8 rem", ".5rem", "8.rem", "-8px", "8vw", "1e3px",
        ] {
            assert!(!is_css_length(width), "{width} should not be a CSS length");
        }
    }
}
