use laravel::time::civil::{Date, DateTime, Time};
use laravel::time::tz::{Offset, TimeZone};
use laravel::time::{Timestamp, ToSpan};

use crate::zone_abbreviation::abbreviation_offset;

const ZONE_SEPARATORS: [char; 3] = ['/', '_', '-'];
const FORMAT_CHARACTERS: [char; 10] = ['d', 'j', 'm', 'n', 'Y', 'y', 'H', 'G', 'i', 's'];

pub(crate) fn timezone(name: &str) -> Result<TimeZone, String> {
    TimeZone::get(name).map_err(|_| {
        format!("the timezone \"{name}\" is not a known IANA timezone, such as \"Europe/Amsterdam\" or \"UTC\"")
    })
}

pub(crate) fn calendar_date_of(value: &str) -> Option<&str> {
    let prefix = digit_date_prefix(value)?;
    let year: i16 = prefix[..4].parse().ok()?;
    let month: i8 = prefix[5..7].parse().ok()?;
    let day: i8 = prefix[8..10].parse().ok()?;

    if year < 1 || Date::new(year, month, day).is_err() {
        return None;
    }

    Some(prefix)
}

pub(crate) fn digit_date_prefix(value: &str) -> Option<&str> {
    let bytes = value.as_bytes();

    if bytes.len() < 10 {
        return None;
    }

    let shaped = bytes[..10]
        .iter()
        .enumerate()
        .all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });

    shaped.then(|| &value[..10])
}

pub(crate) fn has_time(value: &str) -> bool {
    readable_moment(value).is_some_and(|moment| moment.with_time)
}

pub(crate) struct ReadableMoment<'a> {
    pub(crate) date: &'a str,
    pub(crate) with_time: bool,
}

pub(crate) fn readable_moment(value: &str) -> Option<ReadableMoment<'_>> {
    let date = calendar_date_of(value)?;
    let rest = &value[date.len()..];

    if rest.is_empty() {
        return Some(ReadableMoment {
            date,
            with_time: false,
        });
    }

    let rest = rest.strip_prefix([' ', 'T'])?;
    let rest = skip_offset(skip_clock(rest)?)?;

    rest.is_empty().then_some(ReadableMoment {
        date,
        with_time: true,
    })
}

fn skip_clock(text: &str) -> Option<&str> {
    let (hour, rest) = two_digits(text)?;
    let (minute, rest) = two_digits(rest.strip_prefix(':')?)?;

    if hour > 23 || minute > 59 {
        return None;
    }

    let Some(rest) = rest.strip_prefix(':') else {
        return Some(rest);
    };

    let (second, rest) = two_digits(rest)?;

    if second > 59 {
        return None;
    }

    let Some(fraction) = rest.strip_prefix('.') else {
        return Some(rest);
    };

    let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();

    (1..=9).contains(&digits).then(|| &fraction[digits..])
}

fn skip_offset(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix('Z') {
        return Some(rest);
    }

    let Some(rest) = text.strip_prefix(['+', '-']) else {
        return Some(text);
    };

    let (hours, rest) = two_digits(rest)?;
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    let (minutes, rest) = two_digits(rest)?;

    (hours <= 14 && minutes <= 59).then_some(rest)
}

fn two_digits(text: &str) -> Option<(u8, &str)> {
    let bytes = text.as_bytes();

    if bytes.len() < 2 || !bytes[0].is_ascii_digit() || !bytes[1].is_ascii_digit() {
        return None;
    }

    Some(((bytes[0] - b'0') * 10 + (bytes[1] - b'0'), &text[2..]))
}

pub(crate) fn weekday_of(date: &str) -> Option<i8> {
    let date: Date = date.parse().ok()?;

    Some(date.weekday().to_sunday_zero_offset())
}

pub(crate) fn parse(text: &str, timezone: &TimeZone) -> Option<Timestamp> {
    let text = text.trim();
    let today = Timestamp::now().to_zoned_datetime(timezone.clone()).date();

    let relative_day = match text.to_ascii_lowercase().as_str() {
        "now" => return Some(Timestamp::now()),
        "today" | "midnight" => Some(today),
        "tomorrow" => today.tomorrow().ok(),
        "yesterday" => today.yesterday().ok(),
        _ => None,
    };

    if let Some(day) = relative_day {
        return local_timestamp(day.to_datetime(Time::midnight()), timezone);
    }

    let mut scanner = Scanner::new(text);
    let date = scanner.date();
    let mut zone = None;

    if date.is_some() && !scanner.starts_with_time_designator() {
        zone = scanner.zone();
    }

    let clock = match date {
        Some(_) if scanner.is_done() => Clock::default(),
        Some(_) if zone.is_some() => {
            scanner.skip_spaces();

            scanner.clock()?
        }
        Some(_) => {
            let spaced = scanner.skip_spaces();
            let designated = scanner.take_any(&['T', 't']);

            if !spaced && !designated {
                return None;
            }

            scanner.clock()?
        }
        None => scanner.clock()?,
    };

    while let Some(later) = scanner.zone() {
        zone.get_or_insert(later);
    }

    if !scanner.is_done() {
        return None;
    }

    let day = match date {
        Some((year, month, day)) => overflowing_date(year, month, day)?,
        None => today,
    };
    let moment = clock.after(day.to_datetime(Time::midnight()))?;

    match zone {
        Some(Zone::Offset(seconds)) => Offset::from_seconds(seconds)
            .ok()?
            .to_timestamp(moment)
            .ok(),
        Some(Zone::Named(named)) => local_timestamp(moment, &named),
        None => local_timestamp(moment, timezone),
    }
}

pub(crate) fn is_calendar_moment(text: &str) -> bool {
    let mut scanner = Scanner::new(text.trim());
    let Some((year, month, day)) = scanner.date() else {
        return false;
    };
    let (Ok(year), Ok(month), Ok(day)) =
        (i16::try_from(year), i8::try_from(month), i8::try_from(day))
    else {
        return false;
    };

    year >= 1 && Date::new(year, month, day).is_ok() && parse(text, &TimeZone::UTC).is_some()
}

pub(crate) fn local_timestamp(moment: DateTime, timezone: &TimeZone) -> Option<Timestamp> {
    timezone.to_ambiguous_timestamp(moment).later().ok()
}

pub(crate) fn format_in(timestamp: Timestamp, timezone: &TimeZone) -> String {
    timestamp
        .to_zoned_datetime(timezone.clone())
        .datetime()
        .strftime("%Y-%m-%d %H:%M:%S")
        .to_string()
}

pub(crate) fn check_format(format: &str) -> Result<(), String> {
    let mut characters = format.chars();

    while let Some(character) = characters.next() {
        if character == '\\' {
            characters.next();
            continue;
        }

        if character.is_ascii_alphabetic() && !FORMAT_CHARACTERS.contains(&character) {
            return Err(format!(
                "uses the format character \"{character}\", which the port does not read. Use d, j, m, n, Y, y, H, G, i and s"
            ));
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Parsed {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl Parsed {
    pub(crate) fn from_format(format: &str, text: &str) -> Option<Self> {
        let mut parsed = Self {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        };
        let mut scanner = Scanner::new(text);
        let mut characters = format.chars();

        while let Some(character) = characters.next() {
            match character {
                'd' | 'j' => parsed.day = scanner.number(1, 2)?,
                'm' | 'n' => parsed.month = scanner.number(1, 2)?,
                'Y' => parsed.year = scanner.number(1, 4)?,
                'y' => {
                    let year = scanner.number(2, 2)?;
                    parsed.year = if year < 70 { 2000 + year } else { 1900 + year };
                }
                'H' | 'G' => parsed.hour = scanner.number(1, 2)?,
                'i' => parsed.minute = scanner.number(2, 2)?,
                's' => parsed.second = scanner.number(2, 2)?,
                '\\' => {
                    let literal = characters.next()?;

                    if !scanner.take(literal) {
                        return None;
                    }
                }
                literal => {
                    if !scanner.take(literal) {
                        return None;
                    }
                }
            }
        }

        scanner.is_done().then_some(parsed)
    }

    pub(crate) fn to_datetime(self) -> Option<DateTime> {
        let year = i16::try_from(self.year).ok()?;
        let first_of_year = Date::new(year, 1, 1).ok()?;
        let day = first_of_year
            .checked_add((self.month - 1).months())
            .ok()?
            .checked_add((self.day - 1).days())
            .ok()?;

        day.to_datetime(Time::midnight())
            .checked_add((self.hour * 3600 + self.minute * 60 + self.second).seconds())
            .ok()
    }

    pub(crate) fn format(self, format: &str) -> Option<String> {
        let moment = self.to_datetime()?;
        let mut formatted = String::new();
        let mut characters = format.chars();

        while let Some(character) = characters.next() {
            let part = match character {
                'd' => format!("{:02}", moment.day()),
                'j' => moment.day().to_string(),
                'm' => format!("{:02}", moment.month()),
                'n' => moment.month().to_string(),
                'Y' => format!("{:04}", moment.year()),
                'y' => format!("{:02}", moment.year().rem_euclid(100)),
                'H' => format!("{:02}", moment.hour()),
                'G' => moment.hour().to_string(),
                'i' => format!("{:02}", moment.minute()),
                's' => format!("{:02}", moment.second()),
                '\\' => characters.next().map(String::from).unwrap_or_default(),
                literal => literal.to_string(),
            };

            formatted.push_str(&part);
        }

        Some(formatted)
    }
}

#[derive(Default)]
struct Clock {
    hour: i64,
    minute: i64,
    second: i64,
}

impl Clock {
    fn after(&self, midnight: DateTime) -> Option<DateTime> {
        midnight
            .checked_add((self.hour * 3600 + self.minute * 60 + self.second).seconds())
            .ok()
    }
}

enum Zone {
    Offset(i32),
    Named(TimeZone),
}

fn overflowing_date(year: i64, month: i64, day: i64) -> Option<Date> {
    if !(0..=12).contains(&month) || !(0..=31).contains(&day) {
        return None;
    }

    Date::new(i16::try_from(year).ok()?, 1, 1)
        .ok()?
        .checked_add((month - 1).months())
        .ok()?
        .checked_add((day - 1).days())
        .ok()
}

struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    fn is_done(&self) -> bool {
        self.rest.is_empty()
    }

    fn take(&mut self, expected: char) -> bool {
        match self.rest.strip_prefix(expected) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn take_any(&mut self, expected: &[char]) -> bool {
        expected.iter().any(|character| self.take(*character))
    }

    fn number(&mut self, min_digits: usize, max_digits: usize) -> Option<i64> {
        let digits = self
            .rest
            .bytes()
            .take(max_digits)
            .take_while(u8::is_ascii_digit)
            .count();

        if digits < min_digits {
            return None;
        }

        let (number, rest) = self.rest.split_at(digits);
        self.rest = rest;

        number.parse().ok()
    }

    fn date(&mut self) -> Option<(i64, i64, i64)> {
        let start = self.rest;
        let date = (|| {
            let year = self.number(4, 4)?;
            self.take('-').then_some(())?;
            let month = self.number(1, 2)?;
            self.take('-').then_some(())?;
            let day = self.number(1, 2)?;

            Some((year, month, day))
        })();

        if date.is_none() {
            self.rest = start;
        }

        date
    }

    fn clock(&mut self) -> Option<Clock> {
        let hour = self.number(1, 2)?;
        self.take(':').then_some(())?;
        let minute = self.number(2, 2)?;
        let mut second = 0;

        if self.take(':') {
            second = self.number(2, 2)?;

            if self.take('.') {
                self.number(1, 9)?;
            }
        }

        if hour > 24 || minute > 59 || second > 60 {
            return None;
        }

        Some(Clock {
            hour,
            minute,
            second,
        })
    }

    fn skip_spaces(&mut self) -> bool {
        let before = self.rest.len();

        self.rest = self.rest.trim_start_matches(' ');

        self.rest.len() < before
    }

    fn starts_with_time_designator(&self) -> bool {
        let mut characters = self.rest.trim_start_matches(' ').chars();

        matches!(characters.next(), Some('T' | 't'))
            && characters
                .next()
                .is_some_and(|character| character.is_ascii_digit())
    }

    fn zone(&mut self) -> Option<Zone> {
        let start = self.rest;

        self.skip_spaces();

        if self.rest.starts_with("GMT+") || self.rest.starts_with("GMT-") {
            self.rest = &self.rest[3..];
        }

        let zone = self
            .offset()
            .map(Zone::Offset)
            .or_else(|| self.named_zone());

        if zone.is_none() {
            self.rest = start;
        }

        zone
    }

    fn offset(&mut self) -> Option<i32> {
        let sign = if self.take('+') {
            1
        } else if self.take('-') {
            -1
        } else {
            return None;
        };

        let digits = self.rest.bytes().take_while(u8::is_ascii_digit).count();
        let (hours, minutes) = match digits {
            1 | 2 => {
                let hours = self.number(1, 2)?;
                let minutes = if self.take(':') {
                    self.number(2, 2)?
                } else {
                    0
                };

                (hours, minutes)
            }
            3 | 4 => (self.number(digits - 2, digits - 2)?, self.number(2, 2)?),
            _ => return None,
        };

        i32::try_from(sign * (hours * 3600 + minutes * 60)).ok()
    }

    fn named_zone(&mut self) -> Option<Zone> {
        let length = zone_word_length(self.rest);

        if length == 0 {
            return None;
        }

        let word = &self.rest[..length];
        let zone = if word.contains(ZONE_SEPARATORS) {
            if !has_identifier_shape(word) {
                return None;
            }

            Zone::Named(TimeZone::get(word).ok()?)
        } else {
            Zone::Offset(abbreviation_offset(word)?)
        };

        self.rest = &self.rest[length..];

        Some(zone)
    }
}

fn zone_word_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let letters_from = |start: usize| {
        bytes[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count()
    };
    let mut length = letters_from(0);

    if length == 0 {
        return 0;
    }

    while length + 1 < bytes.len() && ZONE_SEPARATORS.contains(&char::from(bytes[length])) {
        let part = letters_from(length + 1);

        if part == 0 {
            break;
        }

        length += 1 + part;
    }

    length
}

fn has_identifier_shape(word: &str) -> bool {
    let first = word.split(ZONE_SEPARATORS).next().unwrap_or_default();
    let mut characters = first.chars();

    characters
        .next()
        .is_some_and(|character| character.is_ascii_uppercase())
        && first.len() > 1
        && characters.all(|character| character.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{
        Parsed, calendar_date_of, has_time, is_calendar_moment, parse, readable_moment, timezone,
    };

    #[test]
    fn it_reads_calendar_dates_like_checkdate() {
        assert_eq!(
            calendar_date_of("2026-10-31T23:30:00-05:00"),
            Some("2026-10-31")
        );
        assert_eq!(calendar_date_of("2026-02-29"), None);
        assert_eq!(calendar_date_of("0000-01-01"), None);
        assert_eq!(calendar_date_of("2026-1-01"), None);
        assert!(has_time("2026-10-12 09:00"));
        assert!(has_time("2026-10-12T09:00"));
        assert!(!has_time("2026-10-12 9:00"));
        assert!(!has_time("2026-10-12"));
    }

    #[test]
    fn it_reads_only_dates_and_moments_in_the_strict_shape() {
        for readable in [
            "2026-10-12",
            "2026-10-12 23:59",
            "2026-10-12T09:00:59.123456789",
            "2026-10-12T09:00Z",
            "2026-10-12T09:00:00+14:00",
            "2026-10-12 09:00-0530",
        ] {
            assert!(readable_moment(readable).is_some(), "{readable}");
        }

        for unreadable in [
            "2026-10-12 9:00",
            "2026-10-12 24:00",
            "2026-10-12 09:60",
            "2026-10-12 09:00:60",
            "2026-10-12 09:00:00.1234567890",
            "2026-10-12 09:00:00.",
            "2026-10-12 09:00+15:00",
            "2026-10-12 09:00+02:60",
            "2026-10-12Z",
            "2026-10-12 09:00 Europe/London",
            "2026-10-12\n",
        ] {
            assert!(readable_moment(unreadable).is_none(), "{unreadable}");
        }
    }

    #[test]
    fn it_reads_a_real_calendar_date_with_an_optional_time_like_the_date_rule() {
        for date in [
            "2026-12-07",
            "2026-1-7",
            "2026-12-07 14:30",
            "2026-12-07T14:30",
            "2026-12-07 14:30:00",
            "2026-12-07T14:30:00.123Z",
            "2026-12-07T14:30:00+01:00",
            "2026-12-07 14:30 Europe/Amsterdam",
            " 2026-12-07 ",
        ] {
            assert!(is_calendar_moment(date), "{date}");
        }

        for not_a_date in [
            "2026-02-30",
            "2026-13-01",
            "0000-01-01",
            "2026-12-07 25:00",
            "2026-12-07 14:30 Mars/Nowhere",
            "14:30",
            "tomorrow",
            "now",
            "07-12-2026",
            "",
        ] {
            assert!(!is_calendar_moment(not_a_date), "{not_a_date}");
        }
    }

    #[test]
    fn it_overflows_out_of_range_values_like_create_from_format() {
        let at = |text: &str| {
            Parsed::from_format("H:i", text)
                .and_then(Parsed::to_datetime)
                .map(|moment| moment.to_string())
        };

        assert_eq!(at("9:15").as_deref(), Some("1970-01-01T09:15:00"));
        assert_eq!(at("24:00").as_deref(), Some("1970-01-02T00:00:00"));
        assert_eq!(at("12:60").as_deref(), Some("1970-01-01T13:00:00"));
        assert_eq!(at("12:00:00"), None);
        assert_eq!(at("9:5"), None);
        assert_eq!(
            Parsed::from_format("H:i", "24:00").and_then(|parsed| parsed.format("H:i")),
            Some("00:00".to_owned())
        );
    }

    #[test]
    fn it_parses_dates_with_an_offset_or_in_the_timezone() {
        let amsterdam = timezone("Europe/Amsterdam").unwrap();
        let at = |text: &str| parse(text, &amsterdam).map(|moment| moment.to_string());

        assert_eq!(
            at("2026-10-12 09:00").as_deref(),
            Some("2026-10-12T07:00:00Z")
        );
        assert_eq!(
            at("2026-10-12T11:00:00+02:00").as_deref(),
            Some("2026-10-12T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05T09:00:00+0100").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(at("2026-02-30").as_deref(), Some("2026-03-01T23:00:00Z"));
        assert_eq!(at("2026-10-00").as_deref(), Some("2026-09-29T22:00:00Z"));
        assert_eq!(at("2026-00-00").as_deref(), Some("2025-11-29T23:00:00Z"));
        assert_eq!(at("2026-00-10").as_deref(), Some("2025-12-09T23:00:00Z"));
        assert_eq!(
            at("2026-01-05 UTC").as_deref(),
            Some("2026-01-05T00:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 +01:00").as_deref(),
            Some("2026-01-04T23:00:00Z")
        );
        assert_eq!(
            at("2026-01-05+01:00").as_deref(),
            Some("2026-01-04T23:00:00Z")
        );
        assert_eq!(at("2026-01-05Z").as_deref(), Some("2026-01-05T00:00:00Z"));
        assert_eq!(
            at("2026-01-05 Europe/London").as_deref(),
            Some("2026-01-05T00:00:00Z")
        );
        assert_eq!(at("2026-01-05 Mars/Nowhere"), None);
        assert_eq!(
            at("2026-01-05 09:00 +01:00").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00  +01:00").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 utc").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 UTC").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 Europe/London").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(at("2026-01-05 09:00 europe/london"), None);
        assert_eq!(at("2026-01-05 09:00 EUROPE/LONDON"), None);
        assert_eq!(
            at("2026-01-05 09:00 Europe/LONDON").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 UTC 09:00").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 Europe/London 09:00").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 +01:00 09:00").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 utc09:00").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 cet").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-07-05 09:00 CET").as_deref(),
            Some("2026-07-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 +2").as_deref(),
            Some("2026-01-05T07:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 +130").as_deref(),
            Some("2026-01-05T07:30:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 GMT+0100").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 09:00 UTC+2").as_deref(),
            Some("2026-01-05T09:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 +01:00 09:00 UTC").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05 T09:00").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(
            at("2026-01-05  09:00").as_deref(),
            Some("2026-01-05T08:00:00Z")
        );
        assert_eq!(at("2026-01-05 09:00 cetx"), None);
        assert_eq!(at("2026-01-05 09:00 Japan"), None);
        assert_eq!(at("2026-01-05 09:00 Mars/Nowhere"), None);
        assert_eq!(
            at("2026-03-29 02:30").as_deref(),
            Some("2026-03-29T01:30:00Z")
        );
        assert_eq!(
            at("2026-10-25 02:30").as_deref(),
            Some("2026-10-25T01:30:00Z")
        );
        assert_eq!(at("not a date"), None);
        assert_eq!(at("2026-13-01"), None);
    }
}
