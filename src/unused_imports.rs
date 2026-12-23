//! Conservative unused-import commenting for the canonical Oreslang formatter.
//!
//! Source imports participate in linked-module initialization, even when
//! their names are not referenced. Only an explicitly reviewed pure import
//! may be commented out. A keep-import marker always takes precedence.

use std::collections::HashSet;

#[derive(Clone, Debug)]
enum Kind {
    Word(String),
    Literal,
    Mark(char),
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    start: usize,
    end: usize,
}

impl Token {
    fn word(&self, expected: &str) -> bool {
        matches!(&self.kind, Kind::Word(s) if s == expected)
    }

    fn mark(&self, expected: char) -> bool {
        matches!(&self.kind, Kind::Mark(ch) if *ch == expected)
    }

    fn name(&self) -> Option<&str> {
        if let Kind::Word(ref name) = self.kind {
            Some(name)
        } else {
            None
        }
    }
}

// Lex only enough source to recognize import bindings and identifier references.
// Strings, line comments, nested block comments, and #symbol literals are not
// references. Backtick templates fail closed because they may interpolate names.
fn tokens(source: &str) -> Option<Vec<Token>> {
    let mut chars = source.char_indices().peekable();
    let mut result = Vec::new();
    while let Some((start, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '/' && chars.peek().is_some_and(|&(_, c)| c == '/') {
            chars.next();
            while let Some(&(_, c)) = chars.peek() {
                if c == '\n' {
                    break;
                }
                chars.next();
            }
            continue;
        }
        if ch == '/' && chars.peek().is_some_and(|&(_, c)| c == '*') {
            chars.next();
            let mut depth = 1usize;
            while let Some((_, c)) = chars.next() {
                if c == '/' && chars.peek().is_some_and(|&(_, n)| n == '*') {
                    chars.next();
                    depth += 1;
                } else if c == '*' && chars.peek().is_some_and(|&(_, n)| n == '/') {
                    chars.next();
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            if depth != 0 {
                return None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '\u{60}' {
            if ch == '\u{60}' {
                return None;
            }
            let mut escaped = false;
            let mut end = None;
            for (i, c) in chars.by_ref() {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == ch {
                    end = Some(i + c.len_utf8());
                    break;
                }
            }
            result.push(Token {
                kind: Kind::Literal,
                start,
                end: end?,
            });
            continue;
        }
        if ch == '#' && chars.peek().is_some_and(|&(_, c)| is_word_start(c)) {
            // Oreslang #name is a Symbol literal, not a variable reference.
            while chars.peek().is_some_and(|&(_, c)| is_word_continue(c)) {
                chars.next();
            }
            continue;
        }
        if is_word_start(ch) {
            let mut end = start + ch.len_utf8();
            while let Some(&(i, c)) = chars.peek() {
                if !is_word_continue(c) {
                    break;
                }
                chars.next();
                end = i + c.len_utf8();
            }
            result.push(Token {
                kind: Kind::Word(source[start..end].to_string()),
                start,
                end,
            });
        } else {
            result.push(Token {
                kind: Kind::Mark(ch),
                start,
                end: start + ch.len_utf8(),
            });
        }
    }
    Some(result)
}

fn is_word_start(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_alphabetic()
}

fn is_word_continue(ch: char) -> bool {
    is_word_start(ch) || ch.is_numeric()
}

fn take_word<'a>(tokens: &'a [Token], at: &mut usize) -> Option<&'a str> {
    let name = tokens.get(*at)?.name()?;
    *at += 1;
    Some(name)
}

fn take_mark(tokens: &[Token], at: &mut usize, mark: char) -> Option<()> {
    if !tokens.get(*at)?.mark(mark) {
        return None;
    }
    *at += 1;
    Some(())
}

fn take_keyword(tokens: &[Token], at: &mut usize, keyword: &str) -> Option<()> {
    if !tokens.get(*at)?.word(keyword) {
        return None;
    }
    *at += 1;
    Some(())
}

// Returns a raw unescaped package selector for conservative binding analysis.
// Resolution, export visibility, capability checks and initialization belong
// to the compiler, not to the formatter.
fn package_literal<'a>(token: &Token, source: &'a str) -> Option<&'a str> {
    if !matches!(&token.kind, Kind::Literal) {
        return None;
    }
    let quoted = source.get(token.start..token.end)?;
    if quoted.len() < 3 {
        return None;
    }
    let quote = quoted.as_bytes()[0];
    if !matches!(quote, b'\'' | b'"') || *quoted.as_bytes().last()? != quote {
        return None;
    }
    let identity = quoted.get(1..quoted.len() - 1)?;
    if identity.is_empty()
        || identity.contains('\\')
        || identity.contains("..")
        || identity.starts_with('.')
        || identity.starts_with('/')
        || identity.ends_with('/')
        || identity.contains("//")
        || !identity
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '@' | '+'))
    {
        return None;
    }
    Some(identity)
}

fn safe_package_alias(name: &str) -> bool {
    let Some(first) = name.chars().next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() && first != '_' {
        return false;
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return false;
    }
    !matches!(
        name,
        "import"
            | "from"
            | "as"
            | "module"
            | "pkg"
            | "class"
            | "actor"
            | "type"
            | "fnc"
            | "pub"
            | "self"
            | "use"
            | "namespace"
    )
}

fn package_implicit_binding(identity: &str) -> Option<String> {
    // Project-root paths (`+/math`) have no implicit package binding.
    if identity.starts_with('+') {
        return None;
    }
    let name = identity.rsplit(['/', '.']).next()?;
    if !safe_package_alias(name) {
        return None;
    }
    Some(name.to_string())
}

fn static_kind(word: &str) -> Option<&'static str> {
    Some(match word {
        "fnc" => "fnc",
        "module" => "module",
        "const" => "const",
        "class" => "class",
        "actor" => "actor",
        "enum" => "enum",
        "type" => "type",
        "trait" => "trait",
        "interface" => "interface",
        "struct" => "struct",
        "contract" => "contract",
        "types" => "types",
        "namespace" | "ns" => "namespace",
        _ => return None,
    })
}

fn is_namespace_kind(kind: Option<&str>) -> bool {
    kind == Some("namespace")
}

/// Parse a dotted qualified name (`std.collections.HashMap`).
fn parse_qualified_name(tokens: &[Token], at: &mut usize) -> Option<Vec<String>> {
    let mut parts = vec![take_word(tokens, at)?.to_string()];
    while tokens.get(*at)?.mark('.') {
        *at += 1;
        parts.push(take_word(tokens, at)?.to_string());
    }
    Some(parts)
}

/// Bind one selector (`export_spec` / `namespace_spec`): a qualified
/// name with an optional `as` alias. With an alias, bind the alias's
/// final component; without one, namespace kinds bind the first
/// component (the qualified binding root) and other kinds bind the
/// final component.
fn bind_selector(
    tokens: &[Token],
    at: &mut usize,
    namespace: bool,
    bindings: &mut Vec<String>,
) -> Option<()> {
    let parts = parse_qualified_name(tokens, at)?;
    if tokens.get(*at).is_some_and(|t| t.word("as")) {
        *at += 1;
        let alias = parse_qualified_name(tokens, at)?;
        bindings.push(alias.last()?.clone());
        return Some(());
    }
    bindings.push(if namespace {
        parts.first()?.clone()
    } else {
        parts.last()?.clone()
    });
    Some(())
}

/// Parse one selector item: a kind-qualified single selector, a
/// kind-first group (`class (C, D)`), or a bare selector inheriting
/// `inherited_kind` (the preceding item's kind, or `None` for the
/// v2 default namespace kind). Returns the kind this item used.
fn parse_item(
    tokens: &[Token],
    at: &mut usize,
    inherited_kind: Option<&'static str>,
    bindings: &mut Vec<String>,
) -> Option<Option<&'static str>> {
    let mut kind = inherited_kind;
    if let Some(word) = tokens.get(*at).and_then(Token::name) {
        if let Some(static_kind) = static_kind(word) {
            kind = Some(static_kind);
            *at += 1;
        }
    }
    if tokens
        .get(*at)
        .is_some_and(|t| t.mark('(') || t.mark('[') || t.mark('{'))
    {
        parse_group(tokens, at, kind, bindings)?;
        return Some(kind);
    }
    if tokens.get(*at).is_some_and(|t| t.mark('*')) {
        *at += 1;
        take_keyword(tokens, at, "as")?;
        bindings.push(take_word(tokens, at)?.to_string());
        return Some(kind);
    }
    bind_selector(tokens, at, is_namespace_kind(kind), bindings)?;
    Some(kind)
}

/// Parse a delimited group: `(` ... `)`, `[` ... `]`, or `{` ... `}`,
/// whose items are comma-separated selectors or nested groups.
/// Unkinded items inherit the group's kind (kind-inside spelling)
/// or the preceding item's kind (outer mixed list). Empty groups
/// fail closed.
fn parse_group(
    tokens: &[Token],
    at: &mut usize,
    inherited_kind: Option<&'static str>,
    bindings: &mut Vec<String>,
) -> Option<()> {
    let close = match tokens.get(*at)? {
        token if token.mark('(') => ')',
        token if token.mark('[') => ']',
        token if token.mark('{') => '}',
        _ => return None,
    };
    *at += 1;
    let mut kind = inherited_kind;
    let mut saw_item = false;
    loop {
        while tokens.get(*at).is_some_and(|t| t.mark(',')) {
            *at += 1;
        }
        if tokens.get(*at)?.mark(close) {
            *at += 1;
            return saw_item.then_some(());
        }
        kind = parse_item(tokens, at, kind, bindings)?;
        saw_item = true;
    }
}

/// Parse a from-import selector list, stopping before `from` or `;`.
fn parse_selector_list(tokens: &[Token], at: &mut usize, bindings: &mut Vec<String>) -> Option<()> {
    if tokens
        .get(*at)
        .is_some_and(|t| t.mark('(') || t.mark('[') || t.mark('{'))
    {
        return parse_group(tokens, at, None, bindings);
    }
    let mut kind: Option<&'static str> = None;
    let mut saw_item = false;
    loop {
        while tokens.get(*at).is_some_and(|t| t.mark(',')) {
            *at += 1;
        }
        if tokens
            .get(*at)
            .is_none_or(|t| t.word("from") || t.mark(';'))
        {
            return saw_item.then_some(());
        }
        kind = parse_item(tokens, at, kind, bindings)?;
        saw_item = true;
    }
}

/// Parse a direct (no-`from`) import: a dotted path, optionally with
/// brace trees after a dotted prefix (`std.{collections.{HashMap}}`),
/// and an optional trailing `as` alias. Binds leaf names and aliases;
/// `self` binds the current prefix's final component.
fn parse_direct(tokens: &[Token], at: &mut usize, bindings: &mut Vec<String>) -> Option<()> {
    let mut kind: Option<&'static str> = None;
    if let Some(word) = tokens.get(*at).and_then(Token::name) {
        if let Some(static_kind) = static_kind(word) {
            kind = Some(static_kind);
            *at += 1;
        }
    }
    let mut prefix: Vec<String> = Vec::new();
    loop {
        prefix.push(take_word(tokens, at)?.to_string());
        if tokens.get(*at)?.mark('.') && tokens.get(*at + 1)?.mark('{') {
            *at += 2;
            parse_brace_tree(tokens, at, &prefix, bindings)?;
            return Some(());
        }
        if tokens.get(*at)?.mark('.') {
            *at += 1;
            continue;
        }
        break;
    }
    if tokens.get(*at).is_some_and(|t| t.word("as")) {
        *at += 1;
        let alias = parse_qualified_name(tokens, at)?;
        bindings.push(alias.last()?.clone());
        return Some(());
    }
    if is_namespace_kind(kind) && prefix.len() > 1 {
        bindings.push(prefix.first()?.clone());
    } else if kind.is_none() && prefix.len() > 1 {
        // An unkinded dotted leaf may expose its natural and full
        // name; bind both conservatively.
        bindings.push(prefix.first()?.clone());
    }
    bindings.push(prefix.last()?.clone());
    Some(())
}

/// Parse a `{ ... }` import tree. Each leaf is an optional kind, a
/// name or `self`, an optional `as` alias, or a nested brace group
/// after a dotted leaf.
fn parse_brace_tree(
    tokens: &[Token],
    at: &mut usize,
    prefix: &[String],
    bindings: &mut Vec<String>,
) -> Option<()> {
    loop {
        while tokens.get(*at).is_some_and(|t| t.mark(',')) {
            *at += 1;
        }
        if tokens.get(*at)?.mark('}') {
            *at += 1;
            return Some(());
        }
        if let Some(word) = tokens.get(*at).and_then(Token::name) {
            if static_kind(word).is_some() {
                *at += 1;
            }
        }
        let leaf = take_word(tokens, at)?.to_string();
        if tokens.get(*at)?.mark('.') && tokens.get(*at + 1)?.mark('{') {
            *at += 2;
            let mut nested = prefix.to_vec();
            nested.push(leaf);
            parse_brace_tree(tokens, at, &nested, bindings)?;
            continue;
        }
        if tokens.get(*at).is_some_and(|t| t.word("as")) {
            *at += 1;
            let alias = parse_qualified_name(tokens, at)?;
            bindings.push(alias.last()?.clone());
        } else if leaf == "self" {
            bindings.push(prefix.last()?.clone());
        } else {
            bindings.push(leaf);
        }
    }
}

/// Parse the source after `from`: a quoted literal, a `pkg` literal,
/// a bare dotted builtin selector (`std.time`), or an unquoted
/// project-root path (`+src/common`).
fn parse_source(tokens: &[Token], at: &mut usize, source: &str) -> Option<()> {
    if tokens.get(*at).is_some_and(|t| t.word("pkg")) {
        *at += 1;
        package_literal(tokens.get(*at)?, source)?;
        *at += 1;
        return Some(());
    }
    if matches!(&tokens.get(*at)?.kind, Kind::Literal) {
        *at += 1;
        return Some(());
    }
    if tokens.get(*at)?.mark('+') {
        *at += 1;
        // Project-root path: word/mark segments until `;`.
        while !tokens.get(*at)?.mark(';') {
            *at += 1;
        }
        return Some(());
    }
    // Bare dotted builtin selector.
    take_word(tokens, at)?;
    while tokens.get(*at)?.mark('.') {
        *at += 1;
        take_word(tokens, at)?;
    }
    Some(())
}

// Returns locally exposed bindings and the token immediately after ';'.
// Unknown or malformed imports are left active rather than guessed at.
fn parse_import(tokens: &[Token], start: usize, source: &str) -> Option<(Vec<String>, usize)> {
    let mut at = start;
    take_keyword(tokens, &mut at, "import")?;
    let mut bindings = Vec::new();
    if tokens.get(at)?.word("pkg") {
        at += 1;
        let literal = tokens.get(at)?;
        let identity = package_literal(literal, source)?;
        at += 1;
        let local_name = if tokens.get(at).is_some_and(|t| t.word("as")) {
            at += 1;
            let alias = parse_qualified_name(tokens, &mut at)?;
            let alias = alias.last()?;
            if !safe_package_alias(alias) {
                return None;
            }
            alias.to_string()
        } else {
            package_implicit_binding(identity)?
        };
        bindings.push(local_name);
        take_mark(tokens, &mut at, ';')?;
        return Some((bindings, at));
    }
    if tokens.get(at)?.mark('*') {
        at += 1;
        take_keyword(tokens, &mut at, "as")?;
        bindings.push(take_word(tokens, &mut at)?.to_string());
        parse_source_after_from(tokens, &mut at, source)?;
        take_mark(tokens, &mut at, ';')?;
        return Some((bindings, at));
    }
    // Locate a top-level `from` to split selectors from the source.
    let mut from_at = None;
    let mut depth: i32 = 0;
    for (offset, token) in tokens[at..].iter().enumerate() {
        if token.mark('(') || token.mark('[') || token.mark('{') {
            depth += 1;
        } else if token.mark(')') || token.mark(']') || token.mark('}') {
            depth -= 1;
        } else if depth == 0 && token.word("from") {
            from_at = Some(at + offset);
            break;
        }
    }
    match from_at {
        Some(from) => {
            parse_selector_list(tokens, &mut at, &mut bindings)?;
            if at != from {
                return None;
            }
            at += 1;
            parse_source(tokens, &mut at, source)?;
        }
        None => {
            parse_direct(tokens, &mut at, &mut bindings)?;
        }
    }
    take_mark(tokens, &mut at, ';')?;
    Some((bindings, at))
}

/// `from` plus a source, for the `* as` compatibility form.
fn parse_source_after_from(tokens: &[Token], at: &mut usize, source: &str) -> Option<()> {
    take_keyword(tokens, at, "from")?;
    parse_source(tokens, at, source)
}

struct Import {
    first: usize,
    last: usize,
    bindings: Vec<String>,
}

// The opt-out is intentionally attached to one import. A marker appearing in
// prose or as a trailing comment on an earlier import must not retain another.
fn dedicated_marker(line: &str, marker: &str) -> bool {
    line.trim()
        .strip_prefix("//")
        .is_some_and(|comment| comment.trim() == marker)
}

fn trailing_marker(line: &str, marker: &str) -> bool {
    // A trailing marker must be after the import's terminal ';'. The import
    // grammar requires its path to be quoted, so URLs containing '//' cannot
    // masquerade as this directive.
    line.rsplit_once("//")
        .is_some_and(|(_, suffix)| suffix.trim() == marker)
}

pub(super) fn comment_unused(source: &str) -> String {
    let Some(all) = tokens(source) else {
        return source.to_owned();
    };
    let mut at = 0;
    // Oreslang imports occur only in the source header, after an optional namespace.
    if all.first().is_some_and(|t| t.word("namespace")) {
        while at < all.len() && !all[at].mark(';') {
            at += 1;
        }
        if at == all.len() {
            return source.to_owned();
        }
        at += 1;
    }

    let lines: Vec<&str> = source.lines().collect();
    // Avoid O(import-count * prefix-length) newline recounting. Byte offsets
    // from char_indices are guaranteed to lie on UTF-8 boundaries.
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(index, _)| index + 1))
        .collect();
    let mut imports = Vec::new();
    while all.get(at).is_some_and(|t| t.word("import")) {
        let first_token = at;
        let Some((bindings, next)) = parse_import(&all, at, source) else {
            return source.to_owned();
        };
        let first_offset = all[first_token].start;
        let last_offset = all[next - 1].end;
        let first = line_starts.partition_point(|&offset| offset <= first_offset) - 1;
        let last = line_starts.partition_point(|&offset| offset < last_offset) - 1;
        // Require an import to own complete physical lines, so comments cannot
        // swallow another declaration that happens to share its line.
        let beginning = line_starts[first];
        let line_end = line_starts
            .get(last + 1)
            .map_or(source.len(), |&offset| offset - 1);
        let after = &source[last_offset..line_end];
        let standalone = source[beginning..first_offset].trim().is_empty()
            && (after.trim().is_empty() || after.trim_start().starts_with("//"));
        if standalone {
            imports.push(Import {
                first,
                last,
                bindings,
            });
        }
        at = next;
    }
    if imports.is_empty() {
        return source.to_owned();
    }

    let references: HashSet<&str> = all[at..].iter().filter_map(Token::name).collect();
    let mut comment = vec![false; lines.len()];
    for import in imports {
        // The trailing directive belongs only on the declaration's final
        // physical line. A selector-level comment inside a multiline import
        // must never authorize disabling an otherwise effectful import.
        let final_line = lines[import.last];
        let keep = trailing_marker(final_line, "oresfmt: keep-import")
            || (import.first > 0
                && dedicated_marker(lines[import.first - 1], "oresfmt: keep-import"));
        let pure = trailing_marker(final_line, "oresfmt: pure-import")
            || (import.first > 0
                && dedicated_marker(lines[import.first - 1], "oresfmt: pure-import"));
        // An unreferenced source import can still trigger the target module's
        // init hook, including through transitive/cyclic dependencies. Lexical
        // absence alone is not proof that disabling the import is safe.
        if pure
            && !keep
            && !import
                .bindings
                .iter()
                .any(|name| references.contains(name.as_str()))
        {
            for flag in &mut comment[import.first..=import.last] {
                *flag = true;
            }
        }
    }
    if !comment.iter().any(|flag| *flag) {
        return source.to_owned();
    }
    let mut result = String::new();
    for (i, line) in lines.iter().enumerate() {
        if comment[i] {
            result.push_str("// ");
        }
        result.push_str(line);
        result.push('\n');
    }
    result
}
