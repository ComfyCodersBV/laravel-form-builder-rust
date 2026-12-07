use laravel::validation::Rule;
use laravel::validation::regex::escape;

use super::compiled::compiled;

const PCRE_SPACE: [char; 6] = [' ', '\t', '\n', '\x0B', '\x0C', '\r'];
const ASCII_DIGIT: &str = "0-9";
const ASCII_WORD: &str = "0-9A-Za-z_";
const ASCII_SPACE: &str = r"\t\n\x0B\x0C\r\x20";
const HORIZONTAL_SPACE: &str =
    r"\t\x20\xA0\x{1680}\x{180E}\x{2000}-\x{200A}\x{202F}\x{205F}\x{3000}";
const VERTICAL_SPACE: &str = r"\n\x0B\x0C\r\x{85}\x{2028}\x{2029}";

const MAX_REPETITION: u32 = 65535;
const UNICODE_ESCAPE: &str = "uses \\u or \\U, which PCRE refuses";
const RANGE_WITH_CLASS: &str = "puts a class such as \\d in a range, which PCRE refuses";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClassItem {
    Start,
    Literal,
    Set,
    RangeDash,
    RangeEnd,
}

#[derive(Clone, Copy)]
pub(crate) enum Matching {
    Regex,
    NotRegex,
}

pub(crate) fn pattern_rule(matching: Matching, delimited: &str) -> Result<Rule, String> {
    let key = match matching {
        Matching::Regex => format!("regex:{delimited}"),
        Matching::NotRegex => format!("not_regex:{delimited}"),
    };

    compiled(key, || {
        let pattern = rust_pattern(delimited)?;
        let rule = match matching {
            Matching::Regex => Rule::regex(&pattern),
            Matching::NotRegex => Rule::not_regex(&pattern),
        };

        rule.map_err(|error| format!("has a pattern that the regex crate does not read: {error}"))
    })
}

pub(crate) fn rust_pattern(delimited: &str) -> Result<String, String> {
    let (body, modifiers) = split_delimiters(delimited)?;
    let modifiers = Modifiers::parse(modifiers)?;
    let translated = Translator::new(&modifiers).translate(body)?;

    Ok(modifiers.wrap(&translated))
}

fn split_delimiters(delimited: &str) -> Result<(&str, &str), String> {
    let trimmed = delimited.trim_start_matches(PCRE_SPACE);
    let Some(start) = trimmed.chars().next() else {
        return Err("needs a pattern between delimiters, such as /^[a-z]+$/".to_owned());
    };

    if !start.is_ascii() || start.is_ascii_alphanumeric() || matches!(start, '\\' | '\0') {
        return Err(
            "needs a delimiter that is not a letter, a digit, a backslash or a character outside ASCII"
                .to_owned(),
        );
    }

    let end = match start {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let inner = &trimmed[1..];
    let mut depth = 1;
    let mut characters = inner.char_indices();

    while let Some((index, character)) = characters.next() {
        if character == '\\' {
            characters.next();
            continue;
        }

        if character == end {
            depth -= 1;

            if depth == 0 {
                return Ok((&inner[..index], &inner[index + 1..]));
            }

            continue;
        }

        if character == start {
            depth += 1;
        }
    }

    Err(format!("has no ending delimiter \"{end}\""))
}

#[derive(Default)]
struct Modifiers {
    caseless: bool,
    multiline: bool,
    dot_all: bool,
    extended: bool,
    utf: bool,
    ungreedy: bool,
    anchored: bool,
    dollar_end_only: bool,
}

impl Modifiers {
    fn parse(text: &str) -> Result<Self, String> {
        let mut modifiers = Self::default();

        for modifier in text.chars() {
            match modifier {
                'i' => modifiers.caseless = true,
                'm' => modifiers.multiline = true,
                's' => modifiers.dot_all = true,
                'x' => modifiers.extended = true,
                'u' => modifiers.utf = true,
                'U' => modifiers.ungreedy = true,
                'A' => modifiers.anchored = true,
                'D' => modifiers.dollar_end_only = true,
                'n' | 'J' | 'S' | 'X' | ' ' | '\n' | '\r' => {}
                other => return Err(format!("has the unknown modifier \"{other}\"")),
            }
        }

        Ok(modifiers)
    }

    fn wrap(&self, pattern: &str) -> String {
        let flags: String = [
            (self.caseless, 'i'),
            (self.multiline, 'm'),
            (self.dot_all, 's'),
            (self.extended, 'x'),
            (self.ungreedy, 'U'),
        ]
        .iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, flag)| *flag)
        .collect();
        let prefix = if flags.is_empty() {
            String::new()
        } else {
            format!("(?{flags})")
        };

        if !self.anchored {
            return format!("{prefix}{pattern}");
        }

        let closing = if self.extended { "\n)" } else { ")" };

        format!(r"{prefix}\A(?:{pattern}{closing}")
    }
}

struct Translator<'a> {
    modifiers: &'a Modifiers,
    output: String,
    after_quantifier: bool,
}

impl<'a> Translator<'a> {
    fn new(modifiers: &'a Modifiers) -> Self {
        Self {
            modifiers,
            output: String::new(),
            after_quantifier: false,
        }
    }

    fn translate(mut self, body: &str) -> Result<String, String> {
        let characters: Vec<char> = body.chars().collect();
        let mut index = 0;

        while index < characters.len() {
            index = self.outside_class(&characters, index)?;
        }

        Ok(self.output)
    }

    fn outside_class(&mut self, characters: &[char], index: usize) -> Result<usize, String> {
        let character = characters[index];
        let quantified = self.after_quantifier;

        self.after_quantifier = false;

        match character {
            '\\' => return self.escape_outside_class(characters, index + 1),
            '[' => return self.class(characters, index + 1),
            '$' if self.modifiers.dollar_end_only => self.output.push('$'),
            '$' => self.output.push_str(r"(?:$|\n\z)"),
            '#' if self.modifiers.extended => {
                let end = characters[index..]
                    .iter()
                    .position(|character| *character == '\n')
                    .map_or(characters.len(), |offset| index + offset + 1);

                self.output.extend(&characters[index..end]);
                self.after_quantifier = quantified;

                return Ok(end);
            }
            '(' => return Ok(self.group(characters, index)),
            '+' if quantified => {
                return Err(
                    "uses a possessive quantifier, which the regex crate does not read".to_owned(),
                );
            }
            '?' if quantified => self.output.push('?'),
            '*' | '+' | '?' => {
                self.output.push(character);
                self.after_quantifier = true;
            }
            '{' => match counted_repetition(characters, index)? {
                Some((repetition, end)) => {
                    self.output.push_str(&repetition);
                    self.after_quantifier = true;

                    return Ok(end);
                }
                None => self.output.push_str(r"\{"),
            },
            '}' => self.output.push_str(r"\}"),
            other if other.is_whitespace() && self.modifiers.extended => {
                self.output.push(other);
                self.after_quantifier = quantified;
            }
            other => self.output.push(other),
        }

        Ok(index + 1)
    }

    fn escape_outside_class(&mut self, characters: &[char], index: usize) -> Result<usize, String> {
        let Some(&escaped) = characters.get(index) else {
            return Err("ends with a backslash".to_owned());
        };
        let utf = self.modifiers.utf;

        match escaped {
            'd' if !utf => self.output.push_str(&format!("[{ASCII_DIGIT}]")),
            'D' if !utf => self.output.push_str(&format!("[^{ASCII_DIGIT}]")),
            'w' if !utf => self.output.push_str(&format!("[{ASCII_WORD}]")),
            'W' if !utf => self.output.push_str(&format!("[^{ASCII_WORD}]")),
            's' if !utf => self.output.push_str(&format!("[{ASCII_SPACE}]")),
            'S' if !utf => self.output.push_str(&format!("[^{ASCII_SPACE}]")),
            'b' if !utf => self.output.push_str(r"(?-u:\b)"),
            'B' if !utf => self.output.push_str(r"(?-u:\B)"),
            'h' => self.output.push_str(&format!("[{HORIZONTAL_SPACE}]")),
            'H' => self.output.push_str(&format!("[^{HORIZONTAL_SPACE}]")),
            'v' => self.output.push_str(&format!("[{VERTICAL_SPACE}]")),
            'V' => self.output.push_str(&format!("[^{VERTICAL_SPACE}]")),
            'Z' => self.output.push_str(r"(?:\n?\z)"),
            'e' => self.output.push_str(r"\x1B"),
            'E' => {}
            'Q' => {
                let (literal, end) = quoted(characters, index + 1);

                self.output.push_str(&escape(&literal));

                return Ok(end);
            }
            '<' | '>' => self.output.push(escaped),
            'u' | 'U' => return Err(UNICODE_ESCAPE.to_owned()),
            'x' | 'p' | 'P' => return Ok(self.braced_escape(characters, index)),
            other if !other.is_ascii() => self.output.push(other),
            other => {
                self.output.push('\\');
                self.output.push(other);
            }
        }

        Ok(index + 1)
    }

    fn class(&mut self, characters: &[char], mut index: usize) -> Result<usize, String> {
        self.output.push('[');

        if characters.get(index) == Some(&'^') {
            self.output.push('^');
            index += 1;
        }

        let mut previous = ClassItem::Start;

        if characters.get(index) == Some(&']') {
            self.output.push_str(r"\]");
            index += 1;
            previous = ClassItem::Literal;
        }

        while let Some(&character) = characters.get(index) {
            let before_end = characters.get(index + 1) == Some(&']');

            match character {
                ']' => {
                    self.output.push(']');
                    return Ok(index + 1);
                }
                '\\' => {
                    let is_set = characters
                        .get(index + 1)
                        .is_some_and(|escaped| "dDwWsShHvV".contains(*escaped));

                    if is_set && previous == ClassItem::RangeDash {
                        return Err(RANGE_WITH_CLASS.to_owned());
                    }

                    index = self.escape_in_class(characters, index + 1)?;
                    previous = match (is_set, previous) {
                        (true, _) => ClassItem::Set,
                        (false, ClassItem::RangeDash) => ClassItem::RangeEnd,
                        (false, _) => ClassItem::Literal,
                    };
                    continue;
                }
                '[' => match posix_class(characters, index) {
                    Some(end) => {
                        if previous == ClassItem::RangeDash {
                            return Err(RANGE_WITH_CLASS.to_owned());
                        }

                        self.posix(&characters[index..end])?;
                        index = end;
                        previous = ClassItem::Set;
                        continue;
                    }
                    None => self.output.push_str(r"\["),
                },
                '-' if previous == ClassItem::Set && !before_end => {
                    return Err(RANGE_WITH_CLASS.to_owned());
                }
                '-' if matches!(previous, ClassItem::Literal) && !before_end => {
                    self.output.push('-');
                    previous = ClassItem::RangeDash;
                    index += 1;
                    continue;
                }
                '-' => self.output.push_str(r"\-"),
                '&' => self.output.push_str(r"\&"),
                '~' => self.output.push_str(r"\~"),
                '#' if self.modifiers.extended => self.output.push_str(r"\#"),
                other if other.is_whitespace() && self.modifiers.extended => {
                    self.output
                        .push_str(&format!(r"\x{{{:X}}}", u32::from(other)));
                }
                other => self.output.push(other),
            }

            previous = match previous {
                ClassItem::RangeDash => ClassItem::RangeEnd,
                _ => ClassItem::Literal,
            };
            index += 1;
        }

        Ok(index)
    }

    fn posix(&mut self, class: &[char]) -> Result<(), String> {
        let text: String = class.iter().collect();

        if !self.modifiers.utf {
            self.output.push_str(&text);
            return Ok(());
        }

        let inner = &text[2..text.len() - 2];
        let (negated, name) = match inner.strip_prefix('^') {
            Some(name) => (true, name),
            None => (false, inner),
        };
        let members = match name {
            "alpha" => r"\p{L}",
            "lower" | "upper" if self.modifiers.caseless => {
                return Err(format!(
                    "uses the class [:{name}:] with the i and u modifiers, which PCRE does not fold and the regex crate does"
                ));
            }
            "lower" => r"\p{Ll}",
            "upper" => r"\p{Lu}",
            "alnum" => r"\p{L}\p{N}",
            "digit" => r"\p{Nd}",
            "space" => r"\s",
            "word" => r"\w",
            "blank" => HORIZONTAL_SPACE,
            "cntrl" => r"\p{Cc}",
            "ascii" | "xdigit" => {
                self.output.push_str(&text);
                return Ok(());
            }
            other => {
                return Err(format!(
                    "uses the class [:{other}:] with the u modifier, which the port does not read"
                ));
            }
        };

        if negated {
            self.output.push_str(&format!("[^{members}]"));
            return Ok(());
        }

        self.output.push_str(members);

        Ok(())
    }

    fn escape_in_class(&mut self, characters: &[char], index: usize) -> Result<usize, String> {
        let Some(&escaped) = characters.get(index) else {
            self.output.push('\\');
            return Ok(index);
        };
        let utf = self.modifiers.utf;

        match escaped {
            'd' if !utf => self.output.push_str(ASCII_DIGIT),
            'D' if !utf => self.output.push_str(&format!("[^{ASCII_DIGIT}]")),
            'w' if !utf => self.output.push_str(ASCII_WORD),
            'W' if !utf => self.output.push_str(&format!("[^{ASCII_WORD}]")),
            's' if !utf => self.output.push_str(ASCII_SPACE),
            'S' if !utf => self.output.push_str(&format!("[^{ASCII_SPACE}]")),
            'h' => self.output.push_str(HORIZONTAL_SPACE),
            'H' => self.output.push_str(&format!("[^{HORIZONTAL_SPACE}]")),
            'v' => self.output.push_str(VERTICAL_SPACE),
            'V' => self.output.push_str(&format!("[^{VERTICAL_SPACE}]")),
            'b' => self.output.push_str(r"\x08"),
            'e' => self.output.push_str(r"\x1B"),
            'E' => {}
            'Q' => {
                let (literal, end) = quoted(characters, index + 1);

                for character in literal.chars() {
                    self.output
                        .push_str(&format!(r"\x{{{:X}}}", u32::from(character)));
                }

                return Ok(end);
            }
            '<' | '>' => self.output.push(escaped),
            'u' | 'U' => return Err(UNICODE_ESCAPE.to_owned()),
            'x' | 'p' | 'P' => return Ok(self.braced_escape(characters, index)),
            other if !other.is_ascii() => self.output.push(other),
            other => {
                self.output.push('\\');
                self.output.push(other);
            }
        }

        Ok(index + 1)
    }

    fn braced_escape(&mut self, characters: &[char], index: usize) -> usize {
        self.output.push('\\');
        self.output.push(characters[index]);

        if characters.get(index + 1) != Some(&'{') {
            return index + 1;
        }

        let end = characters[index + 1..]
            .iter()
            .position(|character| *character == '}')
            .map_or(characters.len(), |offset| index + 1 + offset + 1);

        self.output.extend(&characters[index + 1..end]);

        end
    }

    fn group(&mut self, characters: &[char], index: usize) -> usize {
        let rest = &characters[index..];

        if rest.starts_with(&['(', '?', '#']) {
            return rest
                .iter()
                .position(|character| *character == ')')
                .map_or(characters.len(), |offset| index + offset + 1);
        }

        if rest.starts_with(&['(', '?', '\''])
            && let Some(length) = rest[3..].iter().position(|character| *character == '\'')
        {
            let name: String = rest[3..3 + length].iter().collect();

            self.output.push_str(&format!("(?<{name}>"));

            return index + 3 + length + 1;
        }

        self.output.push('(');

        index + 1
    }
}

fn quoted(characters: &[char], start: usize) -> (String, usize) {
    let end = characters[start..]
        .windows(2)
        .position(|pair| pair == ['\\', 'E'])
        .map_or(characters.len(), |offset| start + offset);
    let literal = characters[start..end].iter().collect();
    let resume = if end == characters.len() {
        end
    } else {
        end + 2
    };

    (literal, resume)
}

fn posix_class(characters: &[char], index: usize) -> Option<usize> {
    let rest = characters.get(index + 1..)?;

    if rest.first() != Some(&':') {
        return None;
    }

    let name_start = if rest.get(1) == Some(&'^') { 2 } else { 1 };
    let name_length = rest[name_start..]
        .iter()
        .take_while(|character| character.is_ascii_lowercase())
        .count();
    let after_name = name_start + name_length;

    (name_length > 0 && rest.get(after_name..after_name + 2) == Some(&[':', ']']))
        .then_some(index + 1 + after_name + 2)
}

fn counted_repetition(
    characters: &[char],
    index: usize,
) -> Result<Option<(String, usize)>, String> {
    let Some(close) = characters[index..]
        .iter()
        .position(|character| *character == '}')
        .map(|offset| index + offset)
    else {
        return Ok(None);
    };
    let inside: String = characters[index + 1..close].iter().collect();
    let mut too_large = false;
    let mut bound = |text: &str| -> Option<Option<u32>> {
        let text = text.trim_matches(PCRE_SPACE);

        if text.is_empty() {
            return Some(None);
        }

        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }

        match text.parse::<u32>() {
            Ok(count) if count <= MAX_REPETITION => Some(Some(count)),
            _ => {
                too_large = true;
                Some(Some(0))
            }
        }
    };
    let repetition = match inside.split_once(',') {
        None => bound(&inside).flatten().map(|count| format!("{{{count}}}")),
        Some((min, max)) => match (bound(min), bound(max)) {
            (Some(Some(min)), Some(None)) => Some(format!("{{{min},}}")),
            (Some(None), Some(Some(max))) => Some(format!("{{0,{max}}}")),
            (Some(Some(min)), Some(Some(max))) => Some(format!("{{{min},{max}}}")),
            _ => None,
        },
    };

    if too_large {
        return Err(format!(
            "repeats more than {MAX_REPETITION} times, which PCRE refuses"
        ));
    }

    Ok(repetition.map(|repetition| (repetition, close + 1)))
}
