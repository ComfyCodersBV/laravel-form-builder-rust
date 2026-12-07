use serde_json::{Map, Value};

use super::{Field, FieldState, kind};
use crate::date::{
    AvailableDate, DateBounds, DisabledDate, MarkedDate, normalize_disabled_dates,
    normalize_weekdays,
};
use crate::moment::{format_in, parse, timezone};
use crate::php::truthy;
use crate::provider::FormSettings;
use crate::rule::FieldRule;

mod sealed {
    pub trait Sealed {}

    impl Sealed for super::kind::Date {}
    impl Sealed for super::kind::DateTime {}
}

pub trait DatePicker: sealed::Sealed {}

impl DatePicker for kind::Date {}
impl DatePicker for kind::DateTime {}

#[derive(Debug, Clone, Default)]
pub(crate) struct DateOptions {
    timezone: Option<String>,
    disabled_weekdays: Vec<u8>,
    disabled_dates: Vec<DisabledDate>,
    validate_bounds: Option<bool>,
    week_numbers: Option<bool>,
    marked_dates_url_set: bool,
    marked_dates: Vec<MarkedDate>,
}

impl Field<kind::Date> {
    pub const BROWSER_TIMEZONE: &'static str = "browser";

    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("date", name);
        field.state.date = Some(Box::default());
        field
    }
}

impl Field<kind::DateTime> {
    pub fn make(name: impl Into<String>) -> Self {
        let mut field = Self::of_type("date", name);
        field.state.date = Some(Box::default());
        field.enable_time(true)
    }
}

impl<K: DatePicker> Field<K> {
    pub fn range(mut self, range: bool) -> Self {
        if range {
            return self.attribute("range", true);
        }

        self.state.attributes.shift_remove("range");
        self
    }

    pub fn enable_time(mut self, enable: bool) -> Self {
        if enable {
            return self.attribute("enableTime", true);
        }

        self.state.attributes.shift_remove("enableTime");
        self
    }

    pub fn touch_picker(mut self, touch: bool) -> Self {
        if touch {
            return self.attribute("touch", true);
        }

        self.state.attributes.shift_remove("touch");
        self
    }

    pub fn clearable(self, clearable: bool) -> Self {
        self.attribute("clearable", clearable)
    }

    pub fn minute_step(self, minutes: i64) -> Self {
        self.attribute("minuteStep", minutes.clamp(1, 60))
    }

    pub fn hours(self, from: i64, to: i64) -> Self {
        let from = from.clamp(0, 23);

        self.attribute("hourFrom", from)
            .attribute("hourTo", to.clamp(0, 23).max(from))
    }

    pub fn min_date(self, date: impl Into<String>) -> Self {
        self.attribute("minDate", date.into())
    }

    pub fn max_date(self, date: impl Into<String>) -> Self {
        self.attribute("maxDate", date.into())
    }

    pub fn min_date_from(self, field: impl Into<String>) -> Self {
        self.linked_bound("minDateFrom", "min_date_from", field.into())
    }

    pub fn max_date_from(self, field: impl Into<String>) -> Self {
        self.linked_bound("maxDateFrom", "max_date_from", field.into())
    }

    fn linked_bound(mut self, key: &str, method: &str, field: String) -> Self {
        if field.trim().is_empty() {
            let problem = format!(
                "the field \"{}\" takes its bound from a field without a name. Pass the name of that field, for example .{method}(\"starts_at\")",
                self.state.name
            );
            self.state.problems.push(problem);

            return self;
        }

        self.attribute(key, field)
    }

    pub fn disabled_weekdays(mut self, weekdays: impl IntoIterator<Item = i64>) -> Self {
        self.date_options().disabled_weekdays = normalize_weekdays(weekdays);
        self
    }

    pub fn disabled_dates(
        mut self,
        dates: impl IntoIterator<Item = impl Into<DisabledDate>>,
    ) -> Self {
        match normalize_disabled_dates(dates) {
            Ok(dates) => self.date_options().disabled_dates.extend(dates),
            Err(problem) => self.add_problem(problem),
        }

        self
    }

    pub fn marked_dates(mut self, dates: impl IntoIterator<Item = impl Into<MarkedDate>>) -> Self {
        for date in dates {
            match date.into().normalized() {
                Ok(marked) => self.date_options().marked_dates.push(marked),
                Err(problem) => self.add_problem(problem),
            }
        }

        self
    }

    pub fn marked_dates_url(mut self, url: impl Into<String>) -> Self {
        let url = url.into();

        self.date_options().marked_dates_url_set = true;

        if url.is_empty() {
            self.state.attributes.shift_remove("markedDatesUrl");
            return self;
        }

        self.attribute("markedDatesUrl", url)
    }

    pub fn validate_bounds(mut self, validate: bool) -> Self {
        self.date_options().validate_bounds = Some(validate);
        self
    }

    pub fn week_starts_on(self, day_of_week: i64) -> Self {
        self.attribute("weekStartsOn", u8::from(day_of_week == 1))
    }

    pub fn week_numbers(mut self, show: bool) -> Self {
        self.date_options().week_numbers = Some(show);
        self
    }

    pub fn format(self, format: impl Into<String>) -> Self {
        self.attribute("format", format.into())
    }

    pub fn locale(self, locale: impl Into<String>) -> Self {
        self.attribute("locale", locale.into())
    }

    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        let timezone = timezone.into();

        if let Err(problem) = picker_timezone(&timezone) {
            self.add_problem(problem);
            return self;
        }

        self.date_options().timezone = Some(timezone);
        self
    }

    pub fn availability_rule(&self) -> Option<AvailableDate> {
        self.state
            .date
            .as_deref()
            .and_then(DateOptions::availability_rule)
    }

    pub fn bounds_rule(&self, settings: &FormSettings) -> Option<DateBounds> {
        self.state.date.as_deref().and_then(|options| {
            options.bounds_rule(&self.state.attributes, settings, &self.state.name)
        })
    }

    fn date_options(&mut self) -> &mut DateOptions {
        self.state.date.get_or_insert_with(Box::default)
    }

    fn add_problem(&mut self, problem: String) {
        let problem = format!("{problem} on field \"{}\"", self.state.name);

        self.state.problems.push(problem);
    }
}

impl DateOptions {
    fn availability_rule(&self) -> Option<AvailableDate> {
        let rule = AvailableDate::of_normalized(
            self.disabled_weekdays.clone(),
            self.disabled_dates.clone(),
        );

        (!rule.is_empty()).then_some(rule)
    }

    fn bounds_rule(
        &self,
        attributes: &Map<String, Value>,
        settings: &FormSettings,
        name: &str,
    ) -> Option<DateBounds> {
        if !self
            .validate_bounds
            .unwrap_or_else(|| settings.validate_date_bounds())
        {
            return None;
        }

        let mut rule = DateBounds::new(
            attributes.get("minDate").and_then(Value::as_str),
            attributes.get("maxDate").and_then(Value::as_str),
            attributes.get("enableTime").is_some_and(truthy),
        )
        .linked(
            attributes.get("minDateFrom").and_then(Value::as_str),
            attributes.get("maxDateFrom").and_then(Value::as_str),
            name,
        );

        if let Some(timezone) = self.timezone(attributes, settings) {
            rule = rule.timezone(timezone);
        }

        (!rule.is_empty()).then_some(rule)
    }

    pub(crate) fn extra_rules(
        &self,
        attributes: &Map<String, Value>,
        settings: &FormSettings,
        name: &str,
    ) -> Vec<FieldRule> {
        self.availability_rule()
            .map(FieldRule::from)
            .into_iter()
            .chain(
                self.bounds_rule(attributes, settings, name)
                    .map(FieldRule::from),
            )
            .collect()
    }

    fn timezone<'a>(
        &'a self,
        attributes: &Map<String, Value>,
        settings: &'a FormSettings,
    ) -> Option<&'a str> {
        if !attributes.get("enableTime").is_some_and(truthy) {
            return None;
        }

        self.timezone
            .as_deref()
            .or_else(|| settings.date_timezone())
            .filter(|timezone| !timezone.is_empty())
    }

    pub(crate) fn extend_schema(
        &self,
        schema: &mut Map<String, Value>,
        attributes: &Map<String, Value>,
        settings: &FormSettings,
    ) {
        let format = attributes
            .get("format")
            .filter(|format| !format.is_null())
            .cloned()
            .or_else(|| settings.date_display_format().map(Value::from))
            .unwrap_or(Value::Null);
        let marked: Vec<Value> = self.marked_dates.iter().map(MarkedDate::to_value).collect();

        for (key, value) in [
            ("format", format),
            (
                "disabledWeekdays",
                Value::from(self.disabled_weekdays.clone()),
            ),
            (
                "disabledDates",
                serde_json::to_value(&self.disabled_dates).unwrap_or_default(),
            ),
            ("markedDates", Value::Array(marked)),
            (
                "weekNumbers",
                Value::Bool(self.week_numbers.unwrap_or_else(|| settings.week_numbers())),
            ),
        ] {
            if truthy(&value) {
                schema.insert(key.to_owned(), value);
            }
        }

        if !self.marked_dates_url_set
            && let Some(url) = settings.marked_dates_url()
        {
            schema.insert("markedDatesUrl".to_owned(), url.into());
        }

        let week_start = attributes
            .get("weekStartsOn")
            .cloned()
            .or_else(|| settings.week_starts_on().map(Value::from));

        if let Some(week_start) = week_start {
            schema.insert("weekStartsOn".to_owned(), week_start);
        }

        if let Some(timezone) = self.timezone(attributes, settings) {
            schema.insert("timezone".to_owned(), timezone.into());
            schema.insert("serverTimezone".to_owned(), settings.timezone().into());
        }
    }

    pub(crate) fn normalize(
        &self,
        value: Value,
        attributes: &Map<String, Value>,
        settings: &FormSettings,
    ) -> Result<Value, String> {
        if self.timezone(attributes, settings).is_none() {
            return Ok(value);
        }

        let application = timezone(settings.timezone())?;
        let convert = |item: Value| match item {
            Value::String(text) if !text.is_empty() => match parse(&text, &application) {
                Some(moment) => Value::String(format_in(moment, &application)),
                None => Value::String(text),
            },
            other => other,
        };

        Ok(match value {
            Value::Array(items) => Value::Array(items.into_iter().map(convert).collect()),
            Value::Object(items) => Value::Object(
                items
                    .into_iter()
                    .map(|(key, item)| (key, convert(item)))
                    .collect(),
            ),
            other => convert(other),
        })
    }
}

impl FieldState {
    pub(crate) fn add_touch_default(
        &self,
        attributes: &mut Map<String, Value>,
        rules: &[FieldRule],
    ) {
        if !attributes.get("touch").is_some_and(truthy) || is_set(attributes, "clearable") {
            return;
        }

        attributes.insert("clearable".to_owned(), Value::Bool(!requires(rules)));
    }
}

pub(crate) fn requires(rules: &[FieldRule]) -> bool {
    rules.iter().any(|rule| rule.as_named() == Some("required"))
}

pub(crate) fn is_set(attributes: &Map<String, Value>, key: &str) -> bool {
    attributes.get(key).is_some_and(|value| !value.is_null())
}

pub(crate) fn picker_timezone(name: &str) -> Result<(), String> {
    if name.is_empty() || name == Field::<kind::Date>::BROWSER_TIMEZONE {
        return Ok(());
    }

    timezone(name).map(|_| ())
}
