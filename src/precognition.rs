use std::collections::{HashMap, HashSet};

use laravel::http::Request;
use laravel::validation::InvalidInput;

const PRECOGNITION: &str = "Precognition";
const PRECOGNITION_SUCCESS: &str = "Precognition-Success";
const VALIDATE_ONLY: &str = "Precognition-Validate-Only";
const VARY: &str = "Vary";
const MAX_VALIDATE_ONLY_LENGTH: usize = 8192;
const MAX_VALIDATE_ONLY_FIELDS: usize = 1000;

#[derive(Debug)]
pub(crate) struct Precognition {
    only: Option<Only>,
}

#[derive(Debug)]
struct Only {
    names: HashSet<String>,
    patterns: HashMap<(usize, Option<String>), Vec<String>>,
}

impl Precognition {
    pub(crate) fn of(request: &Request) -> Option<Self> {
        if request.header(PRECOGNITION) != Some("true") {
            return None;
        }

        let only = request
            .header(VALIDATE_ONLY)
            .filter(|only| only.len() <= MAX_VALIDATE_ONLY_LENGTH)
            .map(|only| only.split(',').map(str::to_owned).collect::<Vec<_>>())
            .filter(|only| only.len() <= MAX_VALIDATE_ONLY_FIELDS)
            .map(|only| {
                let (patterns, names): (Vec<String>, Vec<String>) =
                    only.into_iter().partition(|name| name.contains('*'));

                let mut buckets: HashMap<(usize, Option<String>), Vec<String>> = HashMap::new();

                for pattern in patterns {
                    buckets
                        .entry(bucket_of(&pattern))
                        .or_default()
                        .push(pattern);
                }

                Only {
                    names: names.into_iter().collect(),
                    patterns: buckets,
                }
            });

        Some(Self { only })
    }

    pub(crate) fn validates(&self, attribute: &str) -> bool {
        let Some(only) = &self.only else {
            return true;
        };

        if only.names.contains(attribute) {
            return true;
        }

        let segment_count = attribute.split('.').count();
        let first = attribute.split('.').next().unwrap_or_default();

        [
            (segment_count, Some(first.to_owned())),
            (segment_count, None),
        ]
        .iter()
        .filter_map(|bucket| only.patterns.get(bucket))
        .flatten()
        .any(|pattern| matches_pattern(pattern, attribute))
    }

    pub(crate) fn success() -> laravel::Error {
        laravel::abort(204)
            .with_header(PRECOGNITION, "true")
            .with_header(PRECOGNITION_SUCCESS, "true")
            .with_header(VARY, PRECOGNITION)
    }

    pub(crate) fn invalid(errors: InvalidInput) -> laravel::Error {
        laravel::Error::from(errors)
            .with_header(PRECOGNITION, "true")
            .with_header(VARY, PRECOGNITION)
    }
}

fn bucket_of(pattern: &str) -> (usize, Option<String>) {
    let first = pattern.split('.').next().unwrap_or_default();
    let literal = (!first.contains('*')).then(|| first.to_owned());

    (pattern.split('.').count(), literal)
}

fn matches_pattern(pattern: &str, attribute: &str) -> bool {
    let mut attribute_segments = attribute.split('.');

    for pattern_segment in pattern.split('.') {
        let Some(segment) = attribute_segments.next() else {
            return false;
        };

        if !matches_segment(pattern_segment, segment) {
            return false;
        }
    }

    attribute_segments.next().is_none()
}

fn matches_segment(pattern: &str, segment: &str) -> bool {
    if !pattern.contains('*') {
        return pattern == segment;
    }

    let pattern = pattern.as_bytes();
    let segment = segment.as_bytes();
    let mut pattern_index = 0;
    let mut segment_index = 0;
    let mut last_wildcard: Option<(usize, usize)> = None;

    while segment_index < segment.len() {
        if pattern.get(pattern_index) == Some(&b'*') {
            segment_index += 1;
            pattern_index += 1;
            last_wildcard = Some((pattern_index, segment_index));
            continue;
        }

        if pattern.get(pattern_index) == Some(&segment[segment_index]) {
            pattern_index += 1;
            segment_index += 1;
            continue;
        }

        let Some((resume_pattern, resume_segment)) = last_wildcard else {
            return false;
        };

        pattern_index = resume_pattern;
        segment_index = resume_segment + 1;
        last_wildcard = Some((resume_pattern, segment_index));
    }

    pattern_index == pattern.len()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::matches_pattern;

    #[test]
    fn it_matches_attributes_like_laravels_validate_only_header() {
        for (pattern, attribute) in [
            ("email", "email"),
            ("lines.*", "lines.0"),
            ("lines.*.name", "lines.12.name"),
            ("a*c", "abbc"),
            ("*b", "ab"),
            ("a*b*c", "aXbYc"),
            ("*", "name"),
            ("**", "ab"),
            ("**", "é"),
        ] {
            assert!(
                matches_pattern(pattern, attribute),
                "{pattern} should match {attribute}"
            );
        }

        for (pattern, attribute) in [
            ("email", "email.0"),
            ("email", "e"),
            ("lines.*", "lines."),
            ("lines.*", "lines.0.name"),
            ("*", "a.b"),
            ("a*c", "ac"),
            ("a*b*c", "ab"),
            ("*a", "ab"),
            ("**", "a"),
            ("", "name"),
        ] {
            assert!(
                !matches_pattern(pattern, attribute),
                "{pattern} should not match {attribute}"
            );
        }
    }

    #[test]
    fn a_pattern_full_of_wildcards_does_not_backtrack() {
        let pattern = format!("{}z", "*".repeat(4000));
        let attribute = "a".repeat(4000);
        let started = Instant::now();

        assert!(!matches_pattern(&pattern, &attribute));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
