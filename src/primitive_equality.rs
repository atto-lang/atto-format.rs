//! `==` -> `eq` and `!=` -> `neq` in comparisons proven to be primitive.
//!
//! `eq` compares values and `==` compares identity. A primitive has no
//! identity, so on primitives both spellings mean the same comparison and
//! `eq` is canonical. On objects the choice of operator is meaningful and must
//! survive formatting. This pass therefore needs a proof from the file itself,
//! and leaves the operator alone whenever it has none.
//!
//! One operand proven primitive is enough: comparing a primitive with an
//! object is a type error, so in a valid program the other one is primitive
//! too. An operand is proven when it is:
//! - a number or `true` / `false`;
//! - a name whose every declaration in the file is primitive, and which is
//!   declared in the same callable or as a leading module constant;
//! - `self.field`, where the enclosing type declares a primitive field;
//! - arithmetic, comparison and Boolean expressions over the above.
//!
//! Calls, indexing, other members and strings are never proof.
//!
//! The scan is lexical, so any occurrence of a name that might bind it to
//! something else (a pattern, lambda, import, destructuring or unknown type)
//! disqualifies that name for the whole file. Both spellings share one
//! precedence level in the grammar, so no parentheses are ever needed.

use std::collections::{HashMap, HashSet};

/// Longest operand, pattern or lambda head, in tokens, that is examined.
const SPAN_LIMIT: usize = 512;
const EXPRESSION_DEPTH_LIMIT: usize = 32;
const INFERENCE_ROUNDS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Name,
    Int,
    Float,
    /// String or character literal, never treated as a primitive.
    Quoted,
    Punct,
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    kind: Kind,
    text: &'a str,
    start: usize,
    /// First token on its physical line.
    leads_line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Primitive<'a> {
    /// An integer literal, which takes the type of the other operand.
    IntLiteral,
    Bool,
    Named(&'a str),
}

impl<'a> Primitive<'a> {
    fn from_type_name(name: &'a str) -> Option<Self> {
        match name {
            "bool" | "boolean" => Some(Self::Bool),
            "int" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "uint"
            | "bigint" | "float" | "f32" | "f64" | "decimal" | "char" | "byte" => {
                Some(Self::Named(name))
            }
            _ => None,
        }
    }

    fn is_floating(self) -> bool {
        matches!(self, Self::Named("float" | "f32" | "f64"))
    }

    fn is_integer(self) -> bool {
        match self {
            Self::IntLiteral => true,
            Self::Bool => false,
            Self::Named(name) => !matches!(name, "float" | "f32" | "f64" | "decimal" | "char"),
        }
    }

    fn is_numeric(self) -> bool {
        !matches!(self, Self::Bool | Self::Named("char"))
    }

    /// The shared type of two operands, if they have one.
    fn join(self, other: Self) -> Option<Self> {
        match (self, other) {
            (a, b) if a == b => Some(a),
            (Self::IntLiteral, b) if b.is_integer() => Some(b),
            (a, Self::IntLiteral) if a.is_integer() => Some(a),
            _ => None,
        }
    }
}

pub(crate) fn canonicalize(source: &str) -> String {
    if !source.contains("==") && !source.contains("!=") {
        return source.to_owned();
    }
    let Some(file) = File::scan(source) else {
        return source.to_owned();
    };
    let mut out = String::with_capacity(source.len() + 16);
    let mut copied = 0;
    for index in 0..file.tokens.len() {
        let token = file.tokens[index];
        let word = match token.text {
            "==" => "eq",
            "!=" => "neq",
            _ => continue,
        };
        if token.kind != Kind::Punct || !file.compares_primitives(index) {
            continue;
        }
        let end = token.start + token.text.len();
        out.push_str(&source[copied..token.start]);
        if !out.ends_with(char::is_whitespace) {
            out.push(' ');
        }
        out.push_str(word);
        if !source[end..].starts_with(char::is_whitespace) {
            out.push(' ');
        }
        copied = end;
    }
    out.push_str(&source[copied..]);
    out
}

/// Where a declaration's primitive type comes from.
#[derive(Debug, Clone, Copy)]
enum DeclaredType<'a> {
    Written(Primitive<'a>),
    /// `val x = <expression starting at this token>`.
    Inferred(usize),
}

#[derive(Debug, Clone, Copy)]
struct Declaration<'a> {
    at: usize,
    ty: DeclaredType<'a>,
}

struct File<'a> {
    tokens: Vec<Token<'a>>,
    /// Index of the partner of each bracket token.
    partner: Vec<Option<usize>>,
    declarations: HashMap<&'a str, Vec<Declaration<'a>>>,
    /// Names with at least one occurrence that may bind a non-primitive.
    unknown: HashSet<&'a str>,
    /// Token positions where a callable begins, ascending.
    callables: Vec<usize>,
    /// Token positions of `class`, `actor` and similar keywords, ascending.
    containers: Vec<usize>,
}

impl<'a> File<'a> {
    fn scan(source: &'a str) -> Option<Self> {
        let tokens = tokenize(source);
        let partner = match_brackets(&tokens)?;
        let mut file = Self {
            tokens,
            partner,
            declarations: HashMap::new(),
            unknown: HashSet::new(),
            callables: Vec::new(),
            containers: Vec::new(),
        };
        file.find_boundaries();
        let mut declared_at = HashSet::new();
        for index in 0..file.tokens.len() {
            file.classify_name(index, &mut declared_at);
        }
        for index in 0..file.tokens.len() {
            file.reject_pattern_names(index, &declared_at)?;
        }
        file.settle_inferred_declarations();
        Some(file)
    }

    fn text(&self, index: usize) -> &'a str {
        self.tokens.get(index).map_or("", |token| token.text)
    }

    fn before(&self, index: usize) -> &'a str {
        index
            .checked_sub(1)
            .map_or("", |previous| self.text(previous))
    }

    fn is_name(&self, index: usize) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|token| token.kind == Kind::Name)
    }

    fn leads_line(&self, index: usize) -> bool {
        self.tokens.get(index).is_none_or(|token| token.leads_line)
    }

    /// A name reached through `.`, `::`, `#` or `@` is not a lexical binding.
    fn is_member(&self, index: usize) -> bool {
        matches!(self.before(index), "." | "?." | "#" | "@")
            || (self.before(index) == "::" && !self.leads_line(index) && index >= 2 && {
                let owner = self.tokens[index - 2];
                let colons = self.tokens[index - 1];
                owner.kind == Kind::Name
                    && owner.start + owner.text.len() == colons.start
                    && colons.start + 2 == self.tokens[index].start
            })
    }

    fn find_boundaries(&mut self) {
        for index in 0..self.tokens.len() {
            match self.tokens[index].text {
                "fnc" | "fn" | "mtd" | "routine" | "constructor" if !self.is_member(index) => {
                    self.callables.push(index);
                }
                "class" | "actor" | "struct" | "interface" | "trait" | "protocol" | "contract"
                | "record" | "enum" | "module"
                    if !self.is_member(index) =>
                {
                    self.containers.push(index);
                }
                // `name(...): T`, `name(...) -> T` and `T <- name(...) ::`
                // declare callables without an introducing keyword.
                ")" if matches!(self.text(index + 1), ":" | "->" | "::" | "begin") => {
                    if let Some(open) = self.partner[index] {
                        self.callables.push(open);
                    }
                }
                _ => {}
            }
        }
        self.callables.sort_unstable();
    }

    /// Record what one occurrence of a name says about its type.
    fn classify_name(&mut self, index: usize, declared_at: &mut HashSet<usize>) {
        let token = self.tokens[index];
        if token.kind != Kind::Name
            || Primitive::from_type_name(token.text).is_some()
            || self.is_member(index)
        {
            return;
        }
        if let Some(ty) = self.declaration(index) {
            declared_at.insert(index);
            self.declarations
                .entry(token.text)
                .or_default()
                .push(Declaration { at: index, ty });
        } else if !self.is_plain_use(index) {
            self.unknown.insert(token.text);
        }
    }

    fn declaration(&self, index: usize) -> Option<DeclaredType<'a>> {
        let next = self.text(index + 1);
        // `x: int`
        if next == ":" {
            let ty = Primitive::from_type_name(self.text(index + 2))?;
            let after = self.text(index + 3);
            let ends = matches!(after, "" | "=" | "," | ")" | ";" | "<-" | "}")
                || (self.leads_line(index + 3)
                    && !matches!(after, "|" | "&" | "?" | "[" | "<" | "." | "->" | "=>"));
            return ends.then_some(DeclaredType::Written(ty));
        }
        if index == 0 || self.leads_line(index) {
            return None;
        }
        // `int x`
        if let Some(ty) = Primitive::from_type_name(self.text(index - 1)) {
            let ends = matches!(next, "" | "=" | "," | ")" | ";" | "<-" | "|" | "in")
                || self.leads_line(index + 1);
            return (ends && self.starts_type(index - 1)).then_some(DeclaredType::Written(ty));
        }
        // `val x = 5`
        (next == "="
            && matches!(
                self.text(index - 1),
                "val" | "let" | "const" | "var" | "mut"
            ))
        .then_some(DeclaredType::Inferred(index + 2))
    }

    /// Whether the type name at `index` is a whole type, not the tail of a
    /// union, generic argument or annotation.
    fn starts_type(&self, index: usize) -> bool {
        let Some(previous) = index.checked_sub(1) else {
            return true;
        };
        match self.text(previous) {
            "(" | "," | ";" | "{" | "}" => true,
            "val" | "let" | "const" | "var" | "mut" | "pub" | "private" | "static" | "final"
            | "state" | "for" | "export" => true,
            // Opens a lambda head unless it continues a union type.
            "|" => previous == 0 || matches!(self.before(previous), "(" | "," | "=" | "return"),
            _ => {
                self.leads_line(index)
                    && (self.tokens[previous].kind != Kind::Punct
                        || matches!(self.text(previous), ")" | "]" | "::"))
            }
        }
    }

    /// Whether this occurrence can only read or assign an existing binding.
    fn is_plain_use(&self, index: usize) -> bool {
        let next = self.text(index + 1);
        match next {
            "(" | "@" | ":=" => return false,
            // A record key or argument label with a literal value binds
            // nothing. Any other `name:` may be a declaration.
            ":" => {
                return matches!(
                    self.tokens.get(index + 2),
                    Some(value) if matches!(value.kind, Kind::Int | Kind::Float | Kind::Quoted)
                );
            }
            _ => {}
        }
        if index == 0 || self.leads_line(index) {
            return true;
        }
        let previous = self.tokens[index - 1];
        match previous.kind {
            Kind::Name => matches!(
                previous.text,
                "return"
                    | "if"
                    | "ifnot"
                    | "elif"
                    | "elseif"
                    | "else"
                    | "while"
                    | "until"
                    | "unless"
                    | "then"
                    | "do"
                    | "and"
                    | "or"
                    | "xor"
                    | "not"
                    | "eq"
                    | "neq"
                    | "is"
                    | "in"
                    | "when"
                    | "guard"
                    | "await"
                    | "yield"
                    | "match"
                    | "switch"
                    | "set"
                    | "end"
                    | "fi"
                    | "done"
            ),
            Kind::Punct => match previous.text {
                ">" | ">>" => !self.closes_generic(index - 1),
                "?" => !matches!(next, "=" | "," | ")" | ";" | "<-"),
                "!" => !self.is_name(index.wrapping_sub(2)) || self.leads_line(index - 1),
                "(" | "[" | "{" | "," | ";" | "=" | "==" | "!=" | "<" | "<=" | ">=" | "+" | "-"
                | "*" | "/" | "%" | "&&" | "||" | "^^" | "|" | "&" | "^" | "~" | ":" | "->"
                | "=>" | "<-" | "::" | ".." | "+=" | "-=" | "*=" | "/=" | "%=" | "<<" | "|>"
                | "<|" => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether the `>` at `index` could close `Name<...>`.
    fn closes_generic(&self, index: usize) -> bool {
        let mut depth = self.text(index).len();
        for at in (index.saturating_sub(SPAN_LIMIT)..index).rev() {
            match self.text(at) {
                ">" | ">>" => depth += self.text(at).len(),
                "<" => {
                    depth -= 1;
                    if depth == 0 {
                        return true;
                    }
                }
                ";" => return false,
                _ => {}
            }
        }
        false
    }

    fn reject_names(&mut self, from: usize, to: usize, declared_at: &HashSet<usize>) {
        for index in from..to.min(self.tokens.len()) {
            if self.is_name(index) && !self.is_member(index) && !declared_at.contains(&index) {
                self.unknown.insert(self.tokens[index].text);
            }
        }
    }

    /// Disqualify every name inside a construct that can introduce bindings.
    /// Returns `None` when such a construct is too long to examine.
    fn reject_pattern_names(&mut self, index: usize, declared: &HashSet<usize>) -> Option<()> {
        let text = self.text(index);
        if self.is_name(index) && self.is_member(index) {
            return Some(());
        }
        match text {
            "for" | "case" | "is" | "matches" | "catch" | "import" | "use" | "using" | "with"
            | "over" => {
                let mut end = index + 1;
                while end < self.tokens.len() {
                    if end - index > SPAN_LIMIT {
                        return None;
                    }
                    let stops = match text {
                        "for" => matches!(self.text(end), "in" | "of" | ";" | "do" | "::"),
                        "import" | "use" => {
                            self.text(end) == ";"
                                || (self.leads_line(end)
                                    && self.is_name(end)
                                    && !matches!(self.before(end), "{" | "," | "}" | "from"))
                        }
                        _ => {
                            matches!(
                                self.text(end),
                                "->" | "=>" | "::" | "then" | "do" | ";" | ":"
                            )
                        }
                    };
                    if stops {
                        break;
                    }
                    end += 1;
                }
                // A counted `for int i = 0; ...` header binds by declaration.
                if text != "for" || matches!(self.text(end), "in" | "of") {
                    self.reject_names(index + 1, end, declared);
                }
            }
            // Match arms, lambda heads and map entries.
            "->" | "=>" => {
                let mut start = index;
                while start > 0 {
                    let at = start - 1;
                    if index - at > SPAN_LIMIT {
                        return None;
                    }
                    match self.text(at) {
                        ";" | "," | "{" | "(" | "[" => break,
                        "}" if start != index => break,
                        ")" | "]" | "}" => start = self.partner[at]?,
                        _ => start = at,
                    }
                    if self.leads_line(start) && self.text(start) != "|" {
                        break;
                    }
                }
                if index - start > SPAN_LIMIT {
                    return None;
                }
                self.reject_names(start, index, declared);
            }
            // `(a, b) = pair`, `Some(x) = option`, `{a, b}: Shape`.
            ")" | "}" | "]" if matches!(self.text(index + 1), "=" | ":=" | "<-" | ":") => {
                let open = self.partner[index]?;
                let indexing = text == "]"
                    && open > 0
                    && !self.leads_line(open)
                    && (matches!(self.before(open), ")" | "]")
                        || (self.is_name(open - 1)
                            && !matches!(
                                self.before(open),
                                "val" | "let" | "const" | "var" | "mut"
                            )));
                if !indexing {
                    if index - open > SPAN_LIMIT {
                        return None;
                    }
                    self.reject_names(open, index, declared);
                }
            }
            // `|a, b| ...`
            "|" if index == 0
                || (self.tokens[index - 1].kind == Kind::Punct
                    && !matches!(self.before(index), ")" | "]" | "}"))
                || self.before(index) == "return" =>
            {
                let close = (index + 1..self.tokens.len()).find(|&at| self.text(at) == "|");
                if let Some(close) = close {
                    if close - index > SPAN_LIMIT {
                        return None;
                    }
                    self.reject_names(index + 1, close, declared);
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Disqualify `val x = ...` names whose initializer is not primitive.
    /// Each round can only remove names, so later rounds see earlier losses.
    fn settle_inferred_declarations(&mut self) {
        for round in 0..=INFERENCE_ROUNDS {
            let failed: Vec<&'a str> = self
                .declarations
                .iter()
                .filter(|(name, _)| !self.unknown.contains(*name))
                .filter(|(_, all)| {
                    all.iter().any(|one| match one.ty {
                        DeclaredType::Written(_) => false,
                        DeclaredType::Inferred(_) => {
                            round == INFERENCE_ROUNDS || self.declared_type(one, 0).is_none()
                        }
                    })
                })
                .map(|(name, _)| *name)
                .collect();
            if failed.is_empty() {
                return;
            }
            self.unknown.extend(failed);
        }
    }

    fn declared_type(&self, one: &Declaration<'a>, depth: usize) -> Option<Primitive<'a>> {
        match one.ty {
            DeclaredType::Written(ty) => Some(ty),
            DeclaredType::Inferred(start) => {
                let end = self.operand_end(start)?;
                if !matches!(self.text(end), "" | ";" | ")") && !self.leads_line(end) {
                    return None;
                }
                // An inferred integer has the default integer type.
                match self.expression_type(start, end, depth + 1)? {
                    Primitive::IntLiteral => Some(Primitive::Named("int")),
                    ty => Some(ty),
                }
            }
        }
    }

    fn name_type(&self, index: usize, depth: usize) -> Option<Primitive<'a>> {
        let name = self.tokens[index].text;
        if self.unknown.contains(name) {
            return None;
        }
        let callable = last_before(&self.callables, index);
        let first_nested = self
            .callables
            .first()
            .into_iter()
            .chain(self.containers.first())
            .min()
            .copied()
            .unwrap_or(usize::MAX);
        let one = self.declarations.get(name)?.iter().rev().find(|one| {
            one.at < index && (callable.is_none_or(|start| one.at > start) || one.at < first_nested)
        })?;
        self.declared_type(one, depth)
    }

    /// The type of `self.field`, from the fields that open the nearest type.
    fn field_type(&self, index: usize, depth: usize) -> Option<Primitive<'a>> {
        let name = self.tokens[index].text;
        if self.unknown.contains(name) {
            return None;
        }
        let container = last_before(&self.containers, index)?;
        let first_callable = self.callables.iter().copied().find(|&at| at > container)?;
        let one = self
            .declarations
            .get(name)?
            .iter()
            .find(|one| one.at > container && one.at < first_callable)?;
        self.declared_type(one, depth)
    }

    fn compares_primitives(&self, operator: usize) -> bool {
        // `copy!=x` is an ownership spelling, not a comparison.
        if operator == 0
            || (self.text(operator) == "!="
                && matches!(
                    self.before(operator),
                    "copy" | "take" | "borrow" | "share" | "move"
                ))
        {
            return false;
        }
        let left = self
            .operand_start(operator)
            .and_then(|start| self.expression_type(start, operator, 0));
        let right = || {
            let end = self.operand_end(operator + 1)?;
            self.expression_type(operator + 1, end, 0)
        };
        left.or_else(right).is_some()
    }

    /// Whether a statement or expression can break between these two tokens.
    fn breaks_line_before(&self, index: usize) -> bool {
        self.leads_line(index)
            && !is_infix(self.text(index))
            && index > 0
            && !is_infix(self.text(index - 1))
    }

    /// First token of the operand that ends just before `operator`.
    fn operand_start(&self, operator: usize) -> Option<usize> {
        let mut start = operator;
        while start > 0 && operator - start <= SPAN_LIMIT {
            let at = start - 1;
            if start != operator && self.breaks_line_before(start) {
                return Some(start);
            }
            match self.text(at) {
                "(" | "[" | "{" | "," | ";" | "=" | "<-" | "->" | "=>" | ":" | "::" | "?"
                | "&&" | "||" | "^^" | "&" | "|" | "^" | "return" | "if" | "elif" | "elseif"
                | "else" | "while" | "until" | "unless" | "then" | "do" | "and" | "or" | "xor"
                | "when" | "guard" | "yield" => return Some(start),
                "==" | "!=" | "eq" | "neq" | "is" => return None,
                ")" | "]" | "}" => start = self.partner[at]?,
                _ => start = at,
            }
        }
        (start == 0).then_some(0)
    }

    /// One past the last token of the operand that begins at `start`.
    fn operand_end(&self, start: usize) -> Option<usize> {
        let mut end = start;
        while end < self.tokens.len() && end - start <= SPAN_LIMIT {
            if end != start && self.breaks_line_before(end) {
                return Some(end);
            }
            match self.text(end) {
                ")" | "]" | "}" | "{" | "," | ";" | ":" | "::" | "?" | "->" | "=>" | "&&"
                | "||" | "^^" | "&" | "|" | "^" | "==" | "!=" | "eq" | "neq" | "is" | "then"
                | "do" | "and" | "or" | "xor" | "fi" | "else" | "elif" | "elseif" | "end"
                | "done" | "when" | "if" | "unless" | "begin" => return Some(end),
                "(" | "[" => end = self.partner[end]? + 1,
                _ => end += 1,
            }
        }
        (end == self.tokens.len()).then_some(end)
    }

    fn expression_type(&self, start: usize, end: usize, depth: usize) -> Option<Primitive<'a>> {
        if depth > EXPRESSION_DEPTH_LIMIT {
            return None;
        }
        let mut cursor = Cursor {
            file: self,
            at: start,
            end,
            depth,
        };
        let ty = cursor.logical()?;
        (cursor.at == end).then_some(ty)
    }
}

/// Types one expression. Anything outside this small grammar has no proof.
struct Cursor<'f, 'a> {
    file: &'f File<'a>,
    at: usize,
    end: usize,
    depth: usize,
}

impl<'a> Cursor<'_, 'a> {
    fn peek(&self) -> &'a str {
        if self.at < self.end {
            self.file.text(self.at)
        } else {
            ""
        }
    }

    fn logical(&mut self) -> Option<Primitive<'a>> {
        let mut ty = self.equality()?;
        while matches!(self.peek(), "&&" | "||" | "^^" | "and" | "or" | "xor") {
            let integer_xor = self.peek() == "^^" && ty.is_integer();
            self.at += 1;
            ty = ty.join(self.equality()?)?;
            if ty != Primitive::Bool && !integer_xor {
                return None;
            }
        }
        Some(ty)
    }

    fn equality(&mut self) -> Option<Primitive<'a>> {
        let mut ty = self.comparison()?;
        while matches!(self.peek(), "==" | "!=" | "eq" | "neq") {
            self.at += 1;
            ty.join(self.comparison()?)?;
            ty = Primitive::Bool;
        }
        Some(ty)
    }

    fn comparison(&mut self) -> Option<Primitive<'a>> {
        let ty = self.additive()?;
        if !matches!(self.peek(), "<" | "<=" | ">" | ">=") {
            return Some(ty);
        }
        self.at += 1;
        ty.join(self.additive()?)?
            .is_numeric()
            .then_some(Primitive::Bool)
    }

    fn additive(&mut self) -> Option<Primitive<'a>> {
        let mut ty = self.multiplicative()?;
        while matches!(self.peek(), "+" | "-") {
            self.at += 1;
            ty = ty
                .join(self.multiplicative()?)
                .filter(|ty| ty.is_numeric())?;
        }
        Some(ty)
    }

    fn multiplicative(&mut self) -> Option<Primitive<'a>> {
        let mut ty = self.unary()?;
        while matches!(self.peek(), "*" | "/" | "%") {
            let divides = self.peek() == "/";
            self.at += 1;
            ty = ty.join(self.unary()?).filter(|ty| ty.is_numeric())?;
            // The result type of `int / int` differs between language
            // profiles, so a quotient of integers is not relied on.
            if divides && !ty.is_floating() {
                return None;
            }
        }
        Some(ty)
    }

    fn unary(&mut self) -> Option<Primitive<'a>> {
        let mut negated = false;
        let mut signed = false;
        loop {
            match self.peek() {
                "!" => negated = true,
                "-" | "+" => signed = true,
                _ => break,
            }
            self.at += 1;
        }
        let ty = self.primary()?;
        let fits = (!negated || ty == Primitive::Bool) && (!signed || ty.is_numeric());
        fits.then_some(ty)
    }

    fn primary(&mut self) -> Option<Primitive<'a>> {
        if self.at >= self.end {
            return None;
        }
        let index = self.at;
        let token = self.file.tokens[index];
        self.at += 1;
        match token.kind {
            Kind::Int => Some(Primitive::IntLiteral),
            Kind::Float => Some(Primitive::Named("float")),
            Kind::Name if matches!(token.text, "true" | "false") => Some(Primitive::Bool),
            Kind::Name if token.text == "self" && self.peek() == "." => {
                self.at += 2;
                (self.at <= self.end && self.file.is_name(index + 2))
                    .then(|| self.file.field_type(index + 2, self.depth))?
            }
            Kind::Name => self.file.name_type(index, self.depth),
            Kind::Punct if token.text == "(" => {
                let close = self.file.partner[index]?;
                self.at = close + 1;
                self.file.expression_type(index + 1, close, self.depth + 1)
            }
            _ => None,
        }
    }
}

fn last_before(positions: &[usize], index: usize) -> Option<usize> {
    let count = positions.partition_point(|&at| at < index);
    count.checked_sub(1).map(|last| positions[last])
}

fn is_infix(text: &str) -> bool {
    matches!(
        text,
        "+" | "-"
            | "*"
            | "/"
            | "%"
            | "=="
            | "!="
            | "<"
            | "<="
            | ">"
            | ">="
            | "&&"
            | "||"
            | "^^"
            | "&"
            | "|"
            | "^"
            | "="
            | "<-"
            | "."
            | "?."
            | "?"
            | ":"
            | "|>"
            | "<|"
            | "<<"
            | ">>"
            | "eq"
            | "neq"
            | "is"
            | "and"
            | "or"
            | "xor"
            | "as"
            | "matches"
    )
}

/// Pair up brackets, or give up on a file where they do not nest.
fn match_brackets(tokens: &[Token<'_>]) -> Option<Vec<Option<usize>>> {
    let mut partner = vec![None; tokens.len()];
    let mut open = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Punct {
            continue;
        }
        let expected = match token.text {
            "(" | "[" | "{" => {
                open.push(index);
                continue;
            }
            ")" => "(",
            "]" => "[",
            "}" => "{",
            _ => continue,
        };
        let start = open.pop().filter(|&start| tokens[start].text == expected)?;
        partner[start] = Some(index);
        partner[index] = Some(start);
    }
    open.is_empty().then_some(partner)
}

const OPERATORS: [&str; 33] = [
    "===", "!==", "=:=", "<<<", ">>>", "...", "==", "!=", "<=", ">=", "&&", "||", "^^", "->", "<-",
    "=>", "|>", "<|", ":=", "::", "..", "?.", "??", "++", "--", "+=", "-=", "*=", "/=", "%=", "<<",
    ">>", "!!",
];

fn tokenize(source: &str) -> Vec<Token<'_>> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut leads_line = true;
    while index < bytes.len() {
        let rest = &source[index..];
        let first = rest.chars().next().unwrap_or(' ');
        if first.is_whitespace() {
            leads_line |= first == '\n';
            index += first.len_utf8();
            continue;
        }
        if rest.starts_with("//") {
            index += rest.find('\n').unwrap_or(rest.len());
            continue;
        }
        if rest.starts_with("/*") {
            let length = block_comment_length(rest);
            leads_line |= rest[..length].contains('\n');
            index += length;
            continue;
        }
        let (kind, length) = if matches!(first, '"' | '\'' | '`') {
            (Kind::Quoted, quoted_length(rest))
        } else if first.is_ascii_digit() {
            number(rest)
        } else if first.is_alphabetic() || first == '_' {
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'));
            (Kind::Name, end.unwrap_or(rest.len()))
        } else {
            let operator = OPERATORS
                .iter()
                .find(|operator| rest.starts_with(**operator));
            (
                Kind::Punct,
                operator.map_or(first.len_utf8(), |operator| operator.len()),
            )
        };
        tokens.push(Token {
            kind,
            text: &rest[..length],
            start: index,
            leads_line,
        });
        leads_line = false;
        index += length;
    }
    tokens
}

/// Length of the nested block comment that opens `rest`.
fn block_comment_length(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while index + 1 < bytes.len() {
        match &bytes[index..index + 2] {
            b"/*" => depth += 1,
            b"*/" => depth -= 1,
            _ => {
                index += 1;
                continue;
            }
        }
        index += 2;
        if depth == 0 {
            return index;
        }
    }
    rest.len()
}

fn quoted_length(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    let mut index = 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            byte if byte == bytes[0] => return index + 1,
            _ => {}
        }
        index += 1;
    }
    rest.len()
}

/// Read a number. A form this does not recognize, such as `3i`, is returned
/// as `Quoted` so that it never counts as proof.
fn number(rest: &str) -> (Kind, usize) {
    let bytes = rest.as_bytes();
    let word = |from: usize| {
        let tail = &rest[from..];
        from + tail
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(tail.len())
    };
    let mut end = word(0);
    let mut fraction = false;
    if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
        fraction = true;
        end = word(end + 1);
    }
    let decimal = !rest[..end].starts_with("0x");
    if decimal
        && rest[..end].ends_with(['e', 'E'])
        && matches!(bytes.get(end), Some(b'+' | b'-'))
        && bytes.get(end + 1).is_some_and(u8::is_ascii_digit)
    {
        fraction = true;
        end = word(end + 1);
    }
    let text = &rest[..end];
    let digits = |text: &str, radix: u32| {
        !text.is_empty() && text.chars().all(|c| c == '_' || c.is_digit(radix))
    };
    let integer = digits(text, 10)
        || text.strip_prefix("0x").is_some_and(|tail| digits(tail, 16))
        || text.strip_prefix("0b").is_some_and(|tail| digits(tail, 2))
        || text.strip_prefix("0o").is_some_and(|tail| digits(tail, 8));
    let floating = (fraction || text.contains(['e', 'E']))
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '_' | '.' | 'e' | 'E' | '+' | '-'));
    let kind = if integer {
        Kind::Int
    } else if floating {
        Kind::Float
    } else {
        Kind::Quoted
    };
    (kind, end)
}
