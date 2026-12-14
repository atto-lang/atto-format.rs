# Pipe-template formatter preservation v1 (draft target)

Spec: https://github.com/atto-lang/atto-spec/pull/763. Preserve existing template handling; do not claim a formatter implementation.

Treat literal text and delimiters as opaque source spans, not ordinary layout tokens. Never trim, dedent, normalize newlines, change hash counts, rewrite escapes, or reflow SQL. Preserve the entire literal including holes until a parser-backed semantic-equivalence gate exists. Outside the literal existing whitespace rules continue to apply. Malformed or unknown lexical constructs must fail closed rather than produce altered source.

Golden fragments (the literal spans must be byte-identical before and after formatting):
```atto
const string a = @|He said "hi". It's `ok`.|;
const string b = @#|A | B || C |> f|#;
const string c = @##|literal |# inside|##;
const string d = @|\${literal} \| \\|;
const string e = @|
  deliberately indented

|;
const string f = @#|${call("}")}|#;
const string g = sql<schema=Foo>#|SELECT a || b FROM t|#;
const string h = sql<schema=Foo>|"quoted text"|;
```

Paired controls: ordinary quotes and backticks, annotation @Doc, #symbol, || lambda, |> pipeline, generic comparisons, malformed missing close, wrong hash count, unclosed interpolation, CRLF, Unicode and trailing spaces. Run real parse round-trip and idempotence, and compare emitted guest artifacts for rewrites where the compiler supports them. Host-only golden checks are not guest evidence.

Implementation priority: extend the shared lexical mode scanner and every formatter pass consuming lexical spans, add byte-preservation and malformed-input regressions, then integrate compiler-backed admission. Do not ship blanket regex replacements or use hash-fence detection inside comments or old strings.

Status: NOT_EXECUTED. No formatter code changed by this draft.