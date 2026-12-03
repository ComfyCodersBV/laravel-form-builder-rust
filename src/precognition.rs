use laravel::http::Request;

const PRECOGNITION: &str = "Precognition";
const PRECOGNITION_SUCCESS: &str = "Precognition-Success";
const VALIDATE_ONLY: &str = "Precognition-Validate-Only";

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
            .map(|only| only.split(',').map(str::to_owned).collect());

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
            .with_header("Vary", PRECOGNITION)
    }
}

fn matches_pattern(pattern: &str, attribute: &str) -> bool {
    let Some((prefix, rest)) = pattern.split_once('*') else {
        return pattern == attribute;
    };

    let Some(remaining) = attribute.strip_prefix(prefix) else {
        return false;
    };

    let segment = &remaining[..remaining.find('.').unwrap_or(remaining.len())];

    segment
        .char_indices()
        .map(|(index, character)| index + character.len_utf8())
        .any(|end| matches_pattern(rest, &remaining[end..]))
}

#[cfg(test)]
mod tests {
    use super::matches_pattern;

    #[test]
    fn it_matches_attributes_like_laravels_validate_only_header() {
        for (pattern, attribute) in [
            ("email", "email"),
            ("lines.*", "lines.0"),
            ("lines.*.name", "lines.12.name"),
            ("a*c", "abbc"),
            ("*", "name"),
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
        ] {
            assert!(
                !matches_pattern(pattern, attribute),
                "{pattern} should not match {attribute}"
            );
        }
    }
}
