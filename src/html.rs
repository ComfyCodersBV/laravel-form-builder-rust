pub(crate) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }

    escaped
}

pub(crate) fn strip_tags(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut characters = html.chars().peekable();

    while let Some(character) = characters.next() {
        if character != '<' {
            text.push(character);
            continue;
        }

        if characters
            .peek()
            .is_some_and(|next| next.is_ascii_whitespace() || *next == '\x0B')
        {
            text.push(character);
            continue;
        }

        skip_tag(&mut characters);
    }

    text
}

fn skip_tag(characters: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let rest: String = characters.clone().take(3).collect();

    if rest == "!--" {
        skip_comment(characters);
        return;
    }

    let mut quote: Option<char> = None;
    let mut depth = 1;

    for character in characters.by_ref() {
        if let Some(open) = quote {
            if character == open {
                quote = None;
            }

            continue;
        }

        match character {
            '"' | '\'' => quote = Some(character),
            '<' => depth += 1,
            '>' => {
                depth -= 1;

                if depth == 0 {
                    return;
                }
            }
            _ => {}
        }
    }
}

fn skip_comment(characters: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let mut dashes = 0;

    for character in characters.by_ref().skip(3) {
        if character == '>' && dashes >= 2 {
            return;
        }

        dashes = if character == '-' { dashes + 1 } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::{escape, strip_tags};

    #[test]
    fn it_strips_tags_like_php() {
        assert_eq!(
            strip_tags(r#"<svg class="icon"></svg> <b>Save</b>"#),
            " Save"
        );
        assert_eq!(strip_tags("a < b and c > d"), "a < b and c > d");
        assert_eq!(strip_tags(r#"<a title="x > y">Link</a>"#), "Link");
        assert_eq!(strip_tags("<!-- <b>hidden</b> -->Shown"), "Shown");
        assert_eq!(strip_tags("Cut <b"), "Cut ");
    }

    #[test]
    fn it_escapes_like_laravels_e_helper() {
        assert_eq!(
            escape(r#"<b>"Tom" & 'Jerry'</b>"#),
            "&lt;b&gt;&quot;Tom&quot; &amp; &#039;Jerry&#039;&lt;/b&gt;"
        );
    }
}
