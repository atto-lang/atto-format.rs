//! Conservative statement-root guard for literal-led bare calls.
//! This is deliberately a grammar subset, not a general Atto parser.
//! Complex arguments, receiver resolution and ambiguous identifier operands
//! remain the compiler's responsibility. Never insert a semicolon here.
use crate::{FormatError, LexState, scan_visible_with_literals};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind { Word(String), Scalar, Punct(char) }
#[derive(Clone, Debug)]
struct Token { kind: Kind, line: usize, start: usize, end: usize }

fn tokens(source: &str) -> Vec<Token> {
    let mut result = Vec::new();
    let mut lex = LexState::default();
    for (i, line) in source.lines().enumerate() {
        let visible = scan_visible_with_literals(line, &mut lex);
        let mut at = 0;
        while at < visible.len() {
            let start = at;
            let c = visible[at];
            at += 1;
            if c.is_whitespace() { continue; }
            let kind = if c == '\u{1}' {
                Kind::Scalar
            } else if c.is_ascii_digit() {
                while at < visible.len()
                    && (visible[at].is_ascii_alphanumeric() || visible[at] == '_') {
                    at += 1;
                }
                // Unit suffixes, exponents, bases and other numeric grammar
                // are intentionally outside the simple integer pilot.
                if visible[start..at].iter().all(|x| x.is_ascii_digit() || *x == '_') {
                    Kind::Scalar
                } else {
                    Kind::Punct('\u{2}')
                }
            } else if c.is_alphabetic() || c == '_' {
                while at < visible.len() && (visible[at].is_alphanumeric() || visible[at] == '_') {
                    at += 1;
                }
                Kind::Word(visible[start..at].iter().collect())
            } else {
                Kind::Punct(c)
            };
            result.push(Token { kind, line: i + 1, start, end: at });
        }
    }
    result
}

fn word(t: Option<&Token>) -> Option<&str> {
    match &t?.kind { Kind::Word(s) => Some(s), _ => None }
}
fn punct(t: Option<&Token>, c: char) -> bool {
    t.is_some_and(|t| t.kind == Kind::Punct(c))
}
fn scalar(t: Option<&Token>) -> bool {
    t.is_some_and(|t| t.kind == Kind::Scalar || matches!(&t.kind, Kind::Word(s) if s == "true" || s == "false"))
}
fn gap(a: &Token, b: &Token) -> bool {
    b.line > a.line || (b.line == a.line && b.start > a.end)
}
fn callee(t: Option<&Token>) -> bool {
    word(t).is_some_and(|w| !matches!(w,
        "return" | "let" | "val" | "const" | "mut" | "final" | "set" |
        "fnc" | "routine" | "mtd" | "method" | "constructor" | "define" |
        "class" | "actor" | "struct" | "record" | "enum" | "type" | "module" |
        "pub" | "static" | "private" | "public" | "import" | "export" |
        "if" | "elif" | "elseif" | "else" | "fi" | "then" | "while" |
        "for" | "loop" | "repeat" | "until" | "do" | "done" | "begin" | "end" |
        "match" | "switch" | "select" | "case" | "on" | "when" | "default" |
        "over" | "try" | "catch" | "finally" | "defer" | "recover" |
        "throw" | "raise" | "panic" | "yield" | "await" | "spawn" | "new" |
        "task" | "sync" | "using" | "with" | "as" | "is" | "of" | "in" |
        "readch" | "writech" | "rt" | "unit" | "dimension" | "true" | "false"))
}

// Return the end of a recognized, simple literal-list call or decline the
// island. In particular, operators and arbitrary expression starters are
// not consumed by a guessed precedence parser.
// Recognize only an unmistakable scalar comma list in the nested-call
// diagnostic. This is not a general adjacent-identifier rejection rule.
fn literal_list_end(ts: &[Token], mut at: usize) -> Option<usize> {
    if !scalar(ts.get(at)) { return None; }
    let mut count = 1;
    at += 1;
    while punct(ts.get(at), ',') && scalar(ts.get(at + 1)) {
        count += 1;
        at += 2;
    }
    (count >= 2).then_some(at)
}

fn check_root(ts: &[Token], root: usize) -> Result<(), FormatError> {
    let mut at = root;
    if word(ts.get(at)) == Some("return") {
        at += 1;
    } else if matches!(word(ts.get(at)), Some("let" | "val" | "const")) {
        // Only the ordinary untyped declaration prefix is admitted here.
        if word(ts.get(at + 1)).is_none() || !punct(ts.get(at + 2), '=') {
            return Ok(());
        }
        at += 3;
    }
    if !callee(ts.get(at)) { return Ok(()); }
    let start = at;
    if punct(ts.get(at + 1), '.') && word(ts.get(at + 2)).is_some() {
        at += 2;
    }
    let Some(first) = ts.get(at + 1) else { return Ok(()); };
    // A root call followed by an ungrouped second callee and a literal
    // comma list has no well-defined nested argument boundary.
    if callee(Some(first)) && gap(&ts[at], first) {
        if let Some(inner_first) = ts.get(at + 2) {
            if gap(first, inner_first) && literal_list_end(ts, at + 2)
                .is_some_and(|end| punct(ts.get(end), ';')) {
                return Err(FormatError::new(ts[start].line,
                    "E_BARE_CALL_NESTING: group the nested invocation"));
            }
        }
    }
    // A conventional call's opening parenthesis is not a dedicated
    // grouping delimiter for an unparenthesized first argument.
    if punct(Some(first), '(') && callee(ts.get(at + 2)) {
        if let (Some(inner), Some(inner_first)) = (ts.get(at + 2), ts.get(at + 3)) {
            if gap(inner, inner_first) && literal_list_end(ts, at + 3)
                .is_some_and(|end| punct(ts.get(end), ')')) {
                return Err(FormatError::new(ts[start].line,
                    "E_BARE_CALL_NESTING: group the nested invocation"));
            }
        }
    }
    if !scalar(Some(first)) || !gap(&ts[at], first) { return Ok(()); }
    at += 1;
    // Limit this guard to complete simple literal items. A nested or
    // operator-bearing argument is not certified by this island.
    loop {
        let previous = &ts[at];
        let next = ts.get(at + 1);
        if punct(next, ';') { return Ok(()); }
        if punct(next, ',') {
            if scalar(ts.get(at + 2)) {
                at += 2;
                continue;
            }
            if punct(ts.get(at + 2), ',') || punct(ts.get(at + 2), ';')
                || punct(ts.get(at + 2), '}') || ts.get(at + 2).is_none() {
                return Err(FormatError::new(ts[start].line,
                    "E_BARE_CALL_ARGUMENT: expected argument after comma"));
            }
            return Ok(());
        }
        // Only a true statement boundary is evidence of a missing
        // terminator. Unknown same-line grammar is left alone.
        let boundary = next.is_none() || punct(next, '}')
            || matches!(word(next), Some("end" | "fi" | "done" | "else" | "elif" | "elseif" | "catch" | "finally"))
            || next.is_some_and(|t| t.line > previous.line && matches!(&t.kind, Kind::Word(_) | Kind::Scalar));
        if boundary {
            return Err(FormatError::new(ts[start].line,
                "E_BARE_CALL_TERMINATOR: unparenthesized invocation requires an explicit ';'"));
        }
        return Ok(());
    }
}

pub(crate) fn reject_unterminated_literal_calls(source: &str) -> Result<(), FormatError> {
    let ts = tokens(source);
    let mut grouping = 0usize;
    for (i, t) in ts.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|n| ts.get(n));
        let root = prev.is_none() || punct(prev, ';') || punct(prev, '{') || punct(prev, '}')
            || prev.is_some_and(|p| p.line < t.line
                && !matches!(&p.kind, Kind::Punct(',' | '=' | '+' | '-' | '*' | '/' | '|' | '&' | ':' | '<' | '>' | '.')));
        if grouping == 0 && root { check_root(&ts, i)?; }
        match &t.kind {
            Kind::Punct('(' | '[') => grouping += 1,
            Kind::Punct(')' | ']') => grouping = grouping.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::reject_unterminated_literal_calls as check;
    #[test]
    fn nested_call_boundaries_are_not_guessed() {
        for src in ["foo bar 4, 5;", "foo(bar 4, 5);",
                    "return foo(bar 4, 5);", "let x = foo bar 4, 5;"] {
            assert!(check(src).unwrap_err().message().contains("E_BARE_CALL_NESTING"), "{src}");
        }
        for src in ["foo 4, (bar 5, 6), 8;", "foo(4, (bar 5, 6), 8);",
                    "foo((bar 4, 5));", "foo(bar(4, 5));", "foo bar;",
                    "const int value = 4;", "return foo + 4;", "foo \"bar 4, 5\";"] {
            assert!(check(src).is_ok(), "{src}");
        }
    }

    #[test]
    fn explicit_terminator_and_comments() {
        for src in ["foo 4, 5;", "foo.call\n4,\n5;", "return foo \"a;\", 5;",
                    "foo 4, /* nested /* ; */ */ 5;", "foo(4, 5)",
                    "let x = foo + 4;", "const int n = 4;", "// foo 4, 5",
                    "let text = \"foo 4, 5\";", "foo 4 + 5;"] {
            assert!(check(src).is_ok(), "{src}");
        }
        for src in ["foo 4, 5", "foo.call\n4,\n5", "foo 4, 5 // ;",
                    "foo 4, 5 /* ; */", "fnc f() -> void { foo 4, 5 }",
                    "let n = foo 4, 5\nreturn n;", "return foo 4, 5\nbar 8;"] {
            let err = check(src).unwrap_err();
            assert!(err.message().contains("E_BARE_CALL_TERMINATOR"), "{src}: {err}");
        }
    }
}

/// Lines where adding a terminator or flattening indentation changes a named call.
/// Track complete leading labels, never matching text inside quotes or comments.
#[derive(Default)]
pub(crate) struct NamedLines {
    pub heads: std::collections::HashSet<usize>,
    pub arguments: std::collections::HashSet<usize>,
}

pub(crate) fn named_lines(source: &str) -> NamedLines {
    let mut result = NamedLines::default();
    let ts = tokens(source);
    let item = |i: usize| {
        let (Some(a), Some(b)) = (ts.get(i), ts.get(i + 1)) else { return false };
        if a.line != b.line { return false; }
        let adjacent = a.end == b.start;
        (adjacent && punct(Some(a), ':') && word(Some(b)).is_some())
            || (word(Some(a)).is_some() && !punct(ts.get(i + 2), '=')
                && (punct(Some(b), '=') || (adjacent && punct(Some(b), ':'))))
    };
    let mut i = 0;
    let mut continuation = None;
    while i < ts.len() {
        let line = ts[i].line;
        let mut end = i + 1;
        while end < ts.len() && ts[end].line == line { end += 1; }
        if continuation == Some(ts[i].start) && item(i) {
            result.arguments.insert(line);
            if punct(ts.get(end - 1), ';') { continuation = None; }
            i = end;
            continue;
        }
        continuation = None;
        let mut head = match word(ts.get(i)) {
            Some("return") => i + 1,
            Some("val" | "const" | "let") if punct(ts.get(i + 2), '=') => i + 3,
            _ => i,
        };
        if word(ts.get(head)) == Some("new") { head += 1; }
        if head < end && callee(ts.get(head)) {
            if head + 2 < end && punct(ts.get(head + 1), '.') && word(ts.get(head + 2)).is_some() {
                head += 2;
            } else if head + 3 < end && punct(ts.get(head + 1), ':')
                && punct(ts.get(head + 2), ':') && word(ts.get(head + 3)) == Some("new") {
                head += 3;
            }
            let mut first = head + 1;
            // Ignore labels inside an ordinary delimited call in the first operand.
            if first < end && !item(first) && gap(&ts[head], &ts[first])
                && (scalar(ts.get(first)) || callee(ts.get(first))) {
                let mut depth = 0usize;
                while first < end {
                    if depth == 0 && item(first) && gap(&ts[first - 1], &ts[first]) { break; }
                    match ts[first].kind {
                        Kind::Punct('(') => depth += 1,
                        Kind::Punct(')') if depth > 0 => depth -= 1,
                        Kind::Punct(';' | ',' | '{' | '}' | '?') if depth == 0 => break,
                        _ => {}
                    }
                    first += 1;
                }
            }
            if (first < end || first == head + 1) && item(first) && gap(&ts[first - 1], &ts[first]) {
                if first < end {
                    result.heads.insert(line);
                } else if first == head + 1 && ts[first].start > ts[i].start {
                    result.heads.insert(line);
                    continuation = Some(ts[first].start);
                }
            }
        }
        i = end;
    }
    result
}
