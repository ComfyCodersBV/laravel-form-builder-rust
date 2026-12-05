use laravel::time::civil;
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Map, Value};

use crate::moment::{
    calendar_date_of, digit_date_prefix, has_time, parse, readable_moment, weekday_of,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisabledDate {
    Day(String),
    Range {
        from: Option<String>,
        to: Option<String>,
    },
}

impl DisabledDate {
    pub fn between(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self::Range {
            from: Some(from.into()),
            to: Some(to.into()),
        }
    }

    pub fn starting(from: impl Into<String>) -> Self {
        Self::Range {
            from: Some(from.into()),
            to: None,
        }
    }

    pub fn until(to: impl Into<String>) -> Self {
        Self::Range {
            from: None,
            to: Some(to.into()),
        }
    }

    fn normalized(&self) -> Result<Self, String> {
        match self {
            Self::Day(date) => Ok(Self::Day(disabled_calendar_date(date)?)),
            Self::Range {
                from: None,
                to: None,
            } => Err("a disabled date range needs a from or a to date".to_owned()),
            Self::Range { from, to } => Ok(Self::Range {
                from: from.as_deref().map(disabled_calendar_date).transpose()?,
                to: to.as_deref().map(disabled_calendar_date).transpose()?,
            }),
        }
    }

    fn matches(&self, date: &str) -> bool {
        match self {
            Self::Day(day) => day == date,
            Self::Range { from, to } => {
                from.as_deref().is_none_or(|from| date >= from)
                    && to.as_deref().is_none_or(|to| date <= to)
            }
        }
    }
}

impl From<&str> for DisabledDate {
    fn from(date: &str) -> Self {
        Self::Day(date.to_owned())
    }
}

impl From<String> for DisabledDate {
    fn from(date: String) -> Self {
        Self::Day(date)
    }
}

impl From<civil::Date> for DisabledDate {
    fn from(date: civil::Date) -> Self {
        Self::Day(date.to_string())
    }
}

impl Serialize for DisabledDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Day(date) => serializer.serialize_str(date),
            Self::Range { from, to } => {
                let mut range = serializer.serialize_map(None)?;

                if let Some(from) = from {
                    range.serialize_entry("from", from)?;
                }

                if let Some(to) = to {
                    range.serialize_entry("to", to)?;
                }

                range.end()
            }
        }
    }
}

fn disabled_calendar_date(date: &str) -> Result<String, String> {
    calendar_date_of(date)
        .map(str::to_owned)
        .ok_or_else(|| format!("the disabled date \"{date}\" is not a Y-m-d date or a date object"))
}

#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkedDate {
    from: String,
    to: Option<String>,
    variant: Option<String>,
    label: Option<String>,
}

impl MarkedDate {
    pub fn between(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            to: Some(to.into()),
            ..Self::from(from.into())
        }
    }

    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into()).filter(|variant| !variant.is_empty());
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into()).filter(|label| !label.is_empty());
        self
    }

    pub(crate) fn normalized(&self) -> Result<Self, String> {
        Ok(Self {
            from: marked_calendar_date(&self.from)?,
            to: self.to.as_deref().map(marked_calendar_date).transpose()?,
            variant: self.variant.clone(),
            label: self.label.clone(),
        })
    }

    pub(crate) fn to_value(&self) -> Value {
        let mut marked = Map::new();

        marked.insert("from".to_owned(), self.from.clone().into());

        for (key, value) in [
            ("to", &self.to),
            ("variant", &self.variant),
            ("label", &self.label),
        ] {
            if let Some(value) = value {
                marked.insert(key.to_owned(), value.clone().into());
            }
        }

        Value::Object(marked)
    }
}

impl From<String> for MarkedDate {
    fn from(from: String) -> Self {
        Self {
            from,
            to: None,
            variant: None,
            label: None,
        }
    }
}

impl From<&str> for MarkedDate {
    fn from(from: &str) -> Self {
        Self::from(from.to_owned())
    }
}

impl From<civil::Date> for MarkedDate {
    fn from(date: civil::Date) -> Self {
        Self::from(date.to_string())
    }
}

fn marked_calendar_date(date: &str) -> Result<String, String> {
    digit_date_prefix(date)
        .map(str::to_owned)
        .ok_or_else(|| format!("the marked date \"{date}\" is not a Y-m-d date or a date object"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvailableDate {
    weekdays: Vec<u8>,
    dates: Vec<DisabledDate>,
}

impl AvailableDate {
    pub fn new(
        weekdays: impl IntoIterator<Item = i64>,
        dates: impl IntoIterator<Item = impl Into<DisabledDate>>,
    ) -> crate::Result<Self> {
        let dates = normalize_disabled_dates(dates).map_err(crate::Error::Definition)?;

        Ok(Self {
            weekdays: normalize_weekdays(weekdays),
            dates,
        })
    }

    pub(crate) fn of_normalized(weekdays: Vec<u8>, dates: Vec<DisabledDate>) -> Self {
        Self { weekdays, dates }
    }

    pub fn weekdays(&self) -> &[u8] {
        &self.weekdays
    }

    pub fn dates(&self) -> &[DisabledDate] {
        &self.dates
    }

    pub fn is_empty(&self) -> bool {
        self.weekdays.is_empty() && self.dates.is_empty()
    }

    pub fn is_disabled(&self, date: &str) -> bool {
        let Some(weekday) = weekday_of(date) else {
            return false;
        };

        if self
            .weekdays
            .iter()
            .any(|disabled| i8::try_from(*disabled) == Ok(weekday))
        {
            return true;
        }

        self.dates.iter().any(|disabled| disabled.matches(date))
    }

    pub(crate) fn rejects(&self, value: &str) -> bool {
        calendar_date_of(value).is_some_and(|date| self.is_disabled(date))
    }
}

pub(crate) fn normalize_weekdays(weekdays: impl IntoIterator<Item = i64>) -> Vec<u8> {
    let mut normalized: Vec<u8> = weekdays
        .into_iter()
        .filter_map(|weekday| u8::try_from(weekday).ok())
        .filter(|weekday| *weekday <= 6)
        .collect();

    normalized.sort_unstable();
    normalized.dedup();
    normalized
}

pub(crate) fn normalize_disabled_dates(
    dates: impl IntoIterator<Item = impl Into<DisabledDate>>,
) -> Result<Vec<DisabledDate>, String> {
    dates
        .into_iter()
        .map(|date| date.into().normalized())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateBounds {
    min: Option<String>,
    max: Option<String>,
    with_time: bool,
    timezone: Option<String>,
    min_from: Option<String>,
    max_from: Option<String>,
    name: Option<String>,
}

impl DateBounds {
    pub fn new(min: Option<&str>, max: Option<&str>, with_time: bool) -> Self {
        Self {
            min: readable_bound(min),
            max: readable_bound(max),
            with_time,
            timezone: None,
            min_from: None,
            max_from: None,
            name: None,
        }
    }

    #[must_use]
    pub fn linked(mut self, min_from: Option<&str>, max_from: Option<&str>, name: &str) -> Self {
        self.min_from = min_from.map(str::to_owned);
        self.max_from = max_from.map(str::to_owned);
        self.name = Some(name.to_owned()).filter(|name| !name.is_empty());
        self
    }

    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into())
            .filter(|timezone| !timezone.is_empty() && timezone != crate::Date::BROWSER_TIMEZONE);
        self
    }

    pub fn min(&self) -> Option<&str> {
        self.min.as_deref()
    }

    pub fn max(&self) -> Option<&str> {
        self.max.as_deref()
    }

    pub fn min_from(&self) -> Option<&str> {
        self.min_from.as_deref()
    }

    pub fn max_from(&self) -> Option<&str> {
        self.max_from.as_deref()
    }

    pub fn is_empty(&self) -> bool {
        self.min.is_none()
            && self.max.is_none()
            && self.min_from.is_none()
            && self.max_from.is_none()
    }

    pub(crate) fn linked_path(&self, attribute: &str, field: &str) -> String {
        let Some(name) = self.name.as_deref() else {
            return field.to_owned();
        };

        if !attribute.ends_with(&format!(".{name}")) {
            return field.to_owned();
        }

        let prefix = attribute
            .rfind(name)
            .map_or("", |position| &attribute[..position]);

        format!("{prefix}{field}")
    }

    pub(crate) fn resolved_timezone<'a>(&'a self, application: &'a str) -> &'a str {
        self.timezone.as_deref().unwrap_or(application)
    }

    pub(crate) fn crossed<'a>(
        &'a self,
        value: &str,
        timezone: &laravel::time::tz::TimeZone,
        linked: Linked<'a>,
    ) -> Option<Crossed<'a>> {
        if let Some(min) = later_bound(self.min.as_deref(), linked.min)
            && self.compare(value, min, timezone).is_lt()
        {
            return Some(Crossed::Min(min));
        }

        if let Some(max) = earlier_bound(self.max.as_deref(), linked.max)
            && self.compare(value, max, timezone).is_gt()
        {
            return Some(Crossed::Max(max));
        }

        None
    }

    fn compare(
        &self,
        value: &str,
        bound: &str,
        timezone: &laravel::time::tz::TimeZone,
    ) -> std::cmp::Ordering {
        if self.with_time
            && has_time(bound)
            && let Some(order) = compare_moments(value, bound, timezone)
        {
            return order;
        }

        readable_moment(value)
            .map(|moment| moment.date)
            .cmp(&calendar_date_of(bound))
    }
}

fn compare_moments(
    value: &str,
    bound: &str,
    timezone: &laravel::time::tz::TimeZone,
) -> Option<std::cmp::Ordering> {
    Some(parse(value, timezone)?.cmp(&parse(bound, timezone)?))
}

#[derive(Clone, Copy)]
pub(crate) struct Linked<'a> {
    pub(crate) min: Option<&'a str>,
    pub(crate) max: Option<&'a str>,
}

pub(crate) fn linked_date(value: &str) -> Option<&str> {
    readable_moment(value).map(|moment| moment.date)
}

fn later_bound<'a>(bound: Option<&'a str>, linked: Option<&'a str>) -> Option<&'a str> {
    match (bound, linked) {
        (Some(bound), Some(linked))
            if calendar_date_of(bound).is_some_and(|date| date < linked) =>
        {
            Some(linked)
        }
        (None, linked) => linked,
        (bound, _) => bound,
    }
}

fn earlier_bound<'a>(bound: Option<&'a str>, linked: Option<&'a str>) -> Option<&'a str> {
    match (bound, linked) {
        (Some(bound), Some(linked))
            if calendar_date_of(bound).is_some_and(|date| date > linked) =>
        {
            Some(linked)
        }
        (None, linked) => linked,
        (bound, _) => bound,
    }
}

pub(crate) enum Crossed<'a> {
    Min(&'a str),
    Max(&'a str),
}

fn readable_bound(bound: Option<&str>) -> Option<String> {
    bound
        .filter(|bound| calendar_date_of(bound).is_some())
        .map(str::to_owned)
}
