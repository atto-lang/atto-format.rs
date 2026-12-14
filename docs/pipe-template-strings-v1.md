# Pipe-template formatter preservation v1 (draft target)

Spec: https://github.com/atto-lang/atto-spec/pull/763. Owner-approved custom tags replace the unmerged hash-only proposal. Preserve existing template and annotation handling; no formatter implementation claim.

Treat literal text and delimiters as opaque source spans, not ordinary layout tokens. `@|` opens the simple mode; `@@tag|` opens a custom mode terminated by the exact case-sensitive `tag|`. Reserve `@@` even for malformed tags. Do not interpret `@name`, `@333`, or `@#` as custom template openers. Checked-provider prefixes use these identical explicit introducers; existing quoted/raw/backtick forms remain distinct.

Never trim, dedent, normalize newlines, change tags, rewrite escapes, or reflow SQL. Preserve the entire literal including holes until a parser-backed semantic-equivalence gate exists. Outside the literal existing whitespace rules continue to apply. Malformed or unknown lexical constructs must fail closed rather than produce altered source.

Golden fragments (literal spans must remain byte-identical):
```atto
const string a = @|He said "hi". It's `ok`.|;
const string b = @@333|A | B || C |> f333|;
const string c = @@<<EOF|
  deliberately indented

<<EOF|;
const string d = @@EOF|EOF\| \${literal} \\ EOF|;
const string e = @@###|literal |# inside###|;
const string f = @@HTML|${call("}")}HTML|;
const string g = sql<schema=Foo>@@SQL|SELECT a || b FROM tSQL|;
const string h = sql<>@|SELECT 1|;
const string legacy = |"raw"|;
```

Paired controls: ordinary quotes and backticks, annotation @Doc, #symbol, || lambda, |> pipeline, generic comparisons, partial/overlapping tag matches, case mismatch, numeric/punctuation tags, empty/oversized/invalid tags, unclosed interpolation, CRLF, Unicode payload and trailing spaces. Include tags containing dollar/brace/quote characters; complete delimiter and escaped delimiter take precedence over an interpolation opener at the same position.

Run real parse round-trip and idempotence, and compare emitted guest artifacts for rewrites where the compiler supports them. Host-only golden checks are not guest evidence. Implementation priority: integrate the shared lexical mode scanner into every formatter pass consuming lexical spans; no blanket regex replacements or delimiter detection inside comments or old strings.

Status: NOT_EXECUTED. An interim `pipe_template_guard` runs before all transformations and rejects visible `@|`/`@@` introducers (including nested legacy backtick interpolation) rather than risk changing payload bytes. Ordinary quoted strings/comments are skipped; if legacy raw-fence or malformed lexical boundaries are ambiguous in a file containing possible introducers, the guard conservatively rejects. Full opaque-span formatting and executable compiler equivalence remain pending. Rust regressions are staged in `tests/pipe_template_guard.rs`; no local Rust toolchain available.
