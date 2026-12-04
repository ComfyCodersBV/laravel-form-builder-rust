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
    only: Option<Vec<String>>,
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
            .filter(|only| only.len() <= MAX_VALIDATE_ONLY_FIELDS);

        Some(Self { only })
    }

    pub(crate) fn validates(&self, attribute: &str) -> bool {
        let Some(only) = &self.only else {
            return true;
        };

        only.iter()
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

fn matches_pattern(pattern: &str, attribute: &str) -> bool {
    let pattern_segments: Vec<&str> = pattern.split('.').collect();
    let attribute_segments: Vec<&str> = attribute.split('.').collect();

    pattern_segments.len() == attribute_segments.len()
        && pattern_segments
            .iter()
            .zip(&attribute_segments)
            .all(|(pattern, segment)| matches_segment(pattern, segment))
}

fn matches_segment(pattern: &str, segment: &str) -> bool {
    let segment = segment.as_bytes();
    let mut matched = vec![false; segment.len() + 1];

    matched[0] = true;

    for &character in pattern.as_bytes() {
        let mut next = vec![false; segment.len() + 1];

        for end in 1..=segment.len() {
            next[end] = match character {
                b'*' => matched[end - 1] || next[end - 1],
                literal => matched[end - 1] && segment[end - 1] == literal,
            };
        }

        matched = next;
    }

    matched[segment.len()]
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
