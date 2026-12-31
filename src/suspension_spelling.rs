//! `async fnc` -> `suspends fnc`.
//!
//! Both spellings declare the same suspending function, so the formatter
//! writes one of them. `async` keeps its own meaning on a generator, where it
//! selects `AsyncIterator`, and is left alone on lambdas, routines, actor
//! callables and methods written without `fnc`.

/// The keyword written in place of `async`. All three mean the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SuspensionWord {
    #[default]
    Suspends,
    Susp,
    Partial,
}

impl SuspensionWord {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Suspends => "suspends",
            Self::Susp => "susp",
            Self::Partial => "∂",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        [Self::Suspends, Self::Susp, Self::Partial]
            .into_iter()
            .find(|candidate| candidate.as_str() == word)
    }
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    start: usize,
    quoted: bool,
}

pub(crate) fn canonicalize(source: &str, word: SuspensionWord) -> String {
    if !source.contains("async") {
        return source.to_owned();
    }
    let Some(tokens) = scan(source) else {
        return source.to_owned();
    };
    let mut out = String::with_capacity(source.len() + 16);
    let mut copied = 0;
    for index in 0..tokens.len() {
        if text(&tokens, index) != "async" || !declares_function(&tokens, index) {
            continue;
        }
        out.push_str(&source[copied..tokens[index].start]);
        out.push_str(word.as_str());
        copied = tokens[index].start + "async".len();
    }
    out.push_str(&source[copied..]);
    out
}

fn text<'a>(tokens: &[Token<'a>], index: usize) -> &'a str {
    tokens
        .get(index)
        .filter(|t| !t.quoted)
        .map_or("", |t| t.text)
}

/// Modifiers that may stand between `async` and `fnc`, or before `async`.
/// `critical` and a second suspension word are errors the compiler reports
/// in the author's own spelling.
fn is_modifier(word: &str) -> bool {
    matches!(
        word,
        "define"
            | "pub"
            | "private"
            | "static"
            | "nlex"
            | "pure"
            | "trap"
            | "structural"
            | "abstract"
            | "quantum"
            | "unsafe"
            | "spawns"
    )
}

/// `async [modifiers] fnc name` or `fnc async [modifiers] name`, but not a
/// generator or an actor callable.
fn declares_function(tokens: &[Token], at: usize) -> bool {
    let first_other_before = |mut index: usize| {
        while index > 0 && is_modifier(text(tokens, index - 1)) {
            index -= 1;
        }
        index
    };
    let mut start = first_other_before(at);
    let fnc_comes_first = start > 0 && text(tokens, start - 1) == "fnc";
    if fnc_comes_first {
        start = first_other_before(start - 1);
    }
    if start > 0
        && (matches!(
            text(tokens, start - 1),
            "." | "@"
                | "#"
                | "critical"
                | "async"
                | "suspend"
                | "suspends"
                | "susp"
                | "⧖"
                | "∂"
                | "generator"
                | "actor"
                | "isoactor"
                | "shared"
                | "untrusted"
        ) || start > 1
            && text(tokens, start - 1) == "*"
            && matches!(text(tokens, start - 2), "gen" | "generator"))
    {
        return false;
    }

    let mut name = at + 1;
    while is_modifier(text(tokens, name)) {
        name += 1;
    }
    if !fnc_comes_first {
        if text(tokens, name) != "fnc" {
            return false;
        }
        name += 1;
        while is_modifier(text(tokens, name)) {
            name += 1;
        }
    }
    let (word, next) = (text(tokens, name), text(tokens, name + 1));
    word.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && match word {
            // These are names only when the parameter list follows.
            "gen" | "generator" | "actor" | "isoactor" | "shared" | "untrusted" | "critical"
            | "async" | "suspend" | "suspends" | "susp" => matches!(next, "(" | "<"),
            _ => true,
        }
}

/// Words, quoted literals and single punctuation characters. `None` when a
/// comment or literal does not end, so the file is left alone.
fn scan(source: &str) -> Option<Vec<Token<'_>>> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let c = source[at..].chars().next()?;
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        if source[at..].starts_with("//") {
            at = source[at..].find('\n').map_or(bytes.len(), |n| at + n);
            continue;
        }
        if source[at..].starts_with("/*") {
            let mut depth = 0usize;
            loop {
                if source.get(at..)?.is_empty() {
                    return None;
                }
                if bytes[at..].starts_with(b"/*") {
                    depth += 1;
                    at += 2;
                } else if bytes[at..].starts_with(b"*/") {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    at += source[at..].chars().next()?.len_utf8();
                }
            }
            continue;
        }
        let quoted = matches!(c, '"' | '\'' | '`');
        if quoted {
            at += 1;
            loop {
                let next = source[at..].chars().next()?;
                at += next.len_utf8();
                if next == '\\' {
                    at += source[at..].chars().next()?.len_utf8();
                } else if next == c {
                    break;
                }
            }
        } else if c.is_alphanumeric() || c == '_' {
            at += source[at..]
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(bytes.len() - at);
        } else {
            at += c.len_utf8();
        }
        tokens.push(Token {
            text: &source[start..at],
            start,
            quoted,
        });
    }
    Some(tokens)
}
