const SAFE_SCHEMES: [&str; 4] = ["http", "https", "mailto", "tel"];

const DATA_PREFIX: &str = "data:";

const IMAGE_DATA_PREFIX: &str = "data:image/";

const SAFE_IMAGE_DATA_TYPES: [&str; 7] = ["png", "jpeg", "gif", "webp", "avif", "bmp", "x-icon"];

pub struct SafeHref;

impl SafeHref {
    pub fn is_safe(href: &str) -> bool {
        let href = normalize(href);

        if href.is_empty() {
            return false;
        }

        let Some(scheme) = scheme_of(&href) else {
            return true;
        };

        SAFE_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str())
    }

    pub fn is_safe_file_url(url: &str) -> bool {
        let normalized = normalize(url).to_ascii_lowercase();

        if normalized.starts_with(DATA_PREFIX) {
            return is_safe_image_data(&normalized);
        }

        Self::is_safe(url)
    }
}

fn is_safe_image_data(lowercase_url: &str) -> bool {
    let Some(rest) = lowercase_url.strip_prefix(IMAGE_DATA_PREFIX) else {
        return false;
    };

    SAFE_IMAGE_DATA_TYPES.iter().any(|image_type| {
        rest.strip_prefix(image_type)
            .is_some_and(|after| after.starts_with([';', ',']))
    })
}

fn normalize(href: &str) -> String {
    href.trim_matches(|character: char| character <= '\u{20}')
        .chars()
        .filter(|character| !matches!(character, '\t' | '\n' | '\r'))
        .collect()
}

fn scheme_of(href: &str) -> Option<&str> {
    let (scheme, _) = href.split_once(':')?;
    let mut characters = scheme.chars();
    let starts_with_letter = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    let rest_is_scheme =
        characters.all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character));

    (starts_with_letter && rest_is_scheme).then_some(scheme)
}

#[cfg(test)]
mod tests {
    use super::SafeHref;
    use crate::Radio;

    #[test]
    fn recognises_safe_links() {
        let cases = [
            ("/units/1", true),
            ("units/1", true),
            ("?year=2026", true),
            ("https://example.com", true),
            ("mailto:info@example.com", true),
            ("javascript:alert(1)", false),
            ("vbscript:x", false),
            ("data:text/html,x", false),
            ("java\tscript:alert(1)", false),
            ("java\nscript:alert(1)", false),
            ("\x0cjavascript:alert(1)", false),
            ("\x01javascript:alert(1)", false),
            ("\x01\t", false),
            ("javascript:alert(1)\x00", false),
            ("  \tjava\nscript:alert(1)", false),
            ("ht\ttps://example.com", true),
            ("/units\t/1", true),
        ];

        for (href, safe) in cases {
            assert_eq!(Radio::is_safe_href(href), safe, "{href:?}");
        }
    }

    #[test]
    fn a_file_url_may_also_be_image_data() {
        let cases = [
            ("data:image/png;base64,AAAA", true),
            ("\x0c DATA:Image/png;base64,AAAA", true),
            ("da\tta:image/png;base64,AAAA", true),
            ("data:text/html,x", false),
            ("javascript:alert(1)", false),
            ("/storage/avatar.png", true),
        ];

        for (url, safe) in cases {
            assert_eq!(SafeHref::is_safe_file_url(url), safe, "{url:?}");
        }
    }

    #[test]
    fn a_file_url_only_allows_raster_image_data() {
        let cases = [
            ("data:image/png,AAAA", true),
            ("data:image/jpeg;base64,AAAA", true),
            ("data:image/gif;base64,AAAA", true),
            ("data:image/webp;base64,AAAA", true),
            ("data:image/avif;base64,AAAA", true),
            ("data:image/bmp;base64,AAAA", true),
            ("data:image/x-icon;base64,AAAA", true),
            ("DATA:IMAGE/JPEG;base64,AAAA", true),
            ("data:image/svg+xml;base64,PHN2Zz4=", false),
            ("data:image/svg+xml,<svg onload=alert(1)>", false),
            ("DATA:IMAGE/SVG+XML;base64,PHN2Zz4=", false),
            ("data:image/svg+xml;charset=utf-8,<svg>", false),
            ("\x01data:image/svg+xml,<svg>", false),
            (" \x0cdata:image/svg+xml,<svg>", false),
            ("data:image/sv\tg+xml,<svg>", false),
            ("data:im\nage/svg+xml,<svg>", false),
            ("da\rta:image/svg+xml,<svg>", false),
            ("data:image/pngfoo,AAAA", false),
            ("data:image/png+svg,AAAA", false),
            ("data:image/,AAAA", false),
            ("data:image/png", false),
            ("data:,x", false),
        ];

        for (url, safe) in cases {
            assert_eq!(SafeHref::is_safe_file_url(url), safe, "{url:?}");
        }
    }
}
