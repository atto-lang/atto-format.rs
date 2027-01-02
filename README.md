> **AI agent instructions (organization-wide):** Before working on code, issues, or pull requests, read and follow the [organization `AGENTS.md`](https://github.com/atto-lang/.github/blob/main/AGENTS.md), including its **merge-first stealth-development policy**. Honor any repository-local `AGENTS.md`, explicit holds, and GitHub-enforced rules.

# atto-format

Canonical code formatter and formatting rules for AttoLang source code.

There is deliberately **one format and no style configuration**. The same Rust
library powers the CLI, so editor integrations, CI, and local development use
identical behavior.

## Bare named calls

Ordinary formatting keeps the chosen separator. For a one-time migration,
run `oresfmt --named-colons --dry-run src` to preview changes. Use
`--named-colons --write` to apply them under the usual write checks.

For example, `connect host="api.com" :port` becomes
`connect host: "api.com" :port`. The migration preserves shorthand,
literal contents and comments. It skips nested and ambiguous expressions.
It also accepts stdin, so `oresfmt --named-colons -` can preview a selection.

## Return-type-first callable declarations (draft)

Both `<-` and `•` introduce a named callable with its return type first.
The following forms parse as ordinary functions, and preserve the author's
chosen separator; `fnc` is optional at free/module scope.

```atto
int <- foo()
begin
  return 42;
end.

int• bar()
begin
  return 42;
end.

fnc int <- baz()
begin
  return 42;
end;

fnc int• qux()
begin
  return 42;
end
```

The `begin` opener is a separate line at the declaration's indentation level;
its body receives one two-space indentation level. `end`, `end.`, and `end;`
are accepted closers. In a class or actor, prefer `mtd` instead of `fnc`
for an explicit method marker: `fnc int <- read()` formats as
`mtd int <- read()`. Bare instance methods stay bare. Free/module functions
and `static fnc` retain their existing introducer.

This is a draft syntax proposal pending compiler-backend conformance and
exact-head CI; formatter acceptance alone is not backend implementation proof.

## Canonical concrete field syntax (pre-1.0)

In direct class member declarations, use `final` to seal
the member slot and `mut` to permit mutation through a referenced value.
Local binding declarations retain `const` / `val` / `let` and `=`.

```ores
define class Foo as
  int counter: 5;
  final int limit: 6;
  final mut Map cache: new Map();
end
```

The formatter preserves every explicit direct-class-member binding keyword
(`val`, `let`, `const`, `final`) because each carries distinct semantics in
the production compilers: Java parses a bare type-first field as LET, and
LLVM gives `val` a final slot plus a mutable referent while a bare field has
neither. Eliding `val` therefore changes a program's meaning (the LLVM
fixture `class-val-alias-write-reject` went from rejected to accepted), and an
uninitialized bare `String method;` is parsed by Java as a method header.
Only bare and `final [mut]` type-first initializers canonicalize `=` to `:`;
Java's `parseField` accepts only `=` after `val`/`let`/`const`, so those keep
`=`. Actor state, module bindings, local bindings,
nested declarations, malformed or conflicting qualifiers, and ambiguous
source are not silently migrated, and unsupported named-struct declarations,
trait signatures, and callable-local declarations are left alone.
Formatter output alone does not prove compiler AST equivalence across backends.

Uninitialized `val`, `let`, `const`, and `final` fields remain explicit.
These spellings still require compiler validation, especially where
constructors assign stored fields.

The language's final initialization rules are compiler constraints, not
formatter transformations. Formatting does not make an uninitialized final
field valid, and formatter output is not proof that all backends support
the full field contract.

## Canonical style
## Naming migration and language authority

- two spaces per indentation level, never tabs for indentation;
- static `select`, `nb select`, and `try select` arms are indented one level;
- every `when` and `default` arm has a braced body; legacy `case` select arms are accepted and canonicalized to `when`;
- brace-delimited `switch` and `match ... over` blocks coexist with legacy `end` delimiters; redundant `,`/`;` immediately after switch/match arm bodies are removed, while grouped case alternatives keep their commas;
- braced `switch` `_` fallback and `match ... over` `on _` / `on default` fallback spellings are formatted as `default`, while tuple-pattern `_` discards are preserved;
- LF line endings, no trailing whitespace, one final newline;
- at most one ordinary blank line;
- **two blank lines between sibling executable function/routine/method declarations**;
- in class/actor bodies, legacy `fnc name(...)` formats as `mtd name(...)`;
  explicit `method name(...)` remains explicit, bare methods remain bare,
  and `static fnc` is preserved; instance methods require an explicit lambda
  to be used as callbacks;
- executable declarations and method implementations use the slim arrow `->`,
  except actor callables and top-level legacy `suspend fnc` declarations, which
  use `:` because LLVM requires it there (Java accepts both);
- ordinary free/module callables may use `fnc ... -> Type` followed by an `end`-delimited body; `::` may separate the complete return type from the body and permit compact same-line source; callable-body `as` is rejected; callable-header `do` is retired so `do select` / `do match` remain body-only syntax; new return-type-first forms instead use a separate `begin` followed by an `end` closer at either free-function or class/actor instance-method scope; other supported class methods and actor callables retain their existing brace or double-colon body syntax;
- interface, contract, and trait callable signatures use the type-level fat arrow `=>` (Java's interface parser accepts only `=>`/`:` and LLVM requires `=>` for contracts);
- conditionals canonically use `if ... then` / `elif ... then` / `else` / `fi`, and compact keyword-delimited conditionals are expanded so bodies and `fi` never share a line; brace-form conditionals (`if c { ... } elif d { ... } else { ... } fi`) are also accepted, keep their author's line layout, and still require `fi`, which may share a line with the closing brace (`} fi`);
- `/* ... */` block comments nest, as in the Java and LLVM lexers;
- lines inside an unclosed `(`/`[`, after a line ending in a binary operator, or starting with `.`/`&&`/`||`/`and`/`or` receive one continuation indent level;
- in class/actor bodies, legacy `fnc name(...)` formats as `name(...)`;
  explicit `method name(...)` remains explicit, and `static fnc` is preserved;
  instance methods require an explicit lambda to be used as callbacks;
- executable declarations and method implementations use the slim arrow `->`;
- interface/trait callable signatures use the type-level fat arrow `=>`;
- conditionals canonically use `if ... then` / `elif ... then` / `else` / `fi`, and compact keyword-delimited conditionals are expanded so bodies and `fi` never share a line;
- complete single-line `return` statements receive an explicit trailing semicolon, including bare `return;`; the formatter fails closed rather than inserting a semicolon when a return may continue as a multiline `match`, `select`, cast/member chain, or other continuation;
- declaration modifiers are accepted in compatibility order but rewritten to one canonical order:
  - classes: `[define] [pub] [abstract] class Name ... as`;
  - interfaces/contracts/traits/structs/types: `[define] [pub] interface|contract|trait|struct|type Name ...`;
  - actor declarations/callables: explicit `pub` (if present), effects, then `shared|untrusted` when present, then `actor|isoactor`, then `fnc|routine` for actor callables;
  - package/module callables: `[pub] [quantum] [static] [susp] [generator] [nlex] [pure] [trap] [structural] fnc|routine name ...`; `quantum` is currently meaningful only for `fnc`/`static fnc`, and unsupported quantum combinations are left untouched for compiler diagnostics;
  - `async` on a callable or method is rewritten to its preferred spelling `susp` ([decision](https://github.com/atto-lang/atto-spec/blob/main/decisions/2026-12-31-function-types-and-async.md)). `suspend` and `suspends` are kept as written, generator headers are preserved verbatim, and two suspension markers are left for the compiler to reject. Do not format source for a Java compiler older than atto-source.java#4151, where `async` still returned a `Future`;
  - explicit `private` is accepted by the compiler but **stripped by the formatter** on recognized callables and class/actor members because private is the default (including class fields, constructors, type-first fields, and methods). Named declarations (classes, modules, types, actors) keep explicit `private` so export provenance is not erased. Only `pub` is retained on callables. The formatter never adds `pub` to an unmarked declaration. When `define` exists it precedes `pub`; the `define` keyword itself remains optional **except for module declarations**, which require `define`;
  - `private define module Internal as ... end` and `define private module Internal as ... end` both canonicalize to `define private module Internal as ... end`. `pub define module PublicAPI as ... end` canonicalizes to `define pub module PublicAPI as ... end`. Malformed/conflicting modifiers are preserved for compiler diagnostics, not silently legalized;
  - duplicate/conflicting or comment-separated modifier prefixes are left untouched so the compiler can diagnose them;
  - class headers keep `as` after the complete inheritance/conformance clause.

This repository is maintained at [atto-lang/atto-format.rs](https://github.com/atto-lang/atto-format.rs); use `https://github.com/atto-lang/atto-format.rs.git` for Git remotes and canonical `.atto` source examples. The normative language contract is [atto-spec](https://github.com/atto-lang/atto-spec), with executable guest evidence tracked by [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance). Follow current ownership, borrowing, effects, actor, and syntax rules there; do not infer implemented features from a README or unexecuted CI.


## Purpose

Specify deterministic formatting and round-trip parsing behavior.

## Repository responsibilities

- Keep interfaces, schemas, and behavior documented in a backend-neutral form where applicable.
- Use test fixtures and reproducible evidence to distinguish proposed behavior from implemented behavior.
- Record breaking changes, migration notes, and dependencies on other AttoLang components.

## Return-type formatting rule

Named AttoLang callables must explicitly declare a return type, including `-> void`. Explicit `-> infer` is accepted but a concrete type is preferred. The lexical formatter preserves these annotations, does not synthesize a result for omitted annotations, and refuses to normalize malformed unannotated method headers. A verified formatter rewrite still requires the real compiler to accept both programs and emit byte-identical guest artifacts. See [atto-spec](https://github.com/atto-lang/atto-spec/blob/main/language/explicit-callable-return-types-v1.md).

## Scoped resource layout

The formatter uses two spaces per ordinary indentation level, never tabs.
A braced resource scope (`using expression as resource { ... }`, including
`using await`) adds exactly one space to its body. Nested resource scopes
add one space each; their closing braces align with their respective headers.
Other blocks and multiline expression continuations retain their normal
two-space indentation. This changes
layout only; resource bindings, braces, evaluation order and cleanup
semantics are not rewritten.

```atto
fnc run() -> void {
  using open_resource() as first {
   using open_resource() as second {
    if ready then
      consume(first, second);
    fi
   }
  }
}
```

## Unsafe-block layout (target only)

[Unsafe block layout v1](docs/unsafe-blocks-v1.md) preserves lexical `unsafe { }` scope, nested braces, explicit unsafe callable headers, and safe near-miss literals. This is not an implemented formatter rewrite or compiler/guest parity claim.

## Validation

Validation should rely on checked-in tests and exact-commit CI results. When reporting parity, distinguish **passed**, **failed**, **unsupported**, and **not executed**. Avoid inferring guest-runtime support from host-only tests.

## Status and development

This README records the intended role of this repository; it is not a claim of feature completeness. Consult the source tree and workflow files for actual implementation and verified build commands. Contributions should preserve compatibility with the canonical language contract.

## Ecosystem

- [AttoLang](https://github.com/atto-lang)
- [Language specification](https://github.com/atto-lang/atto-spec)
- [Cross-platform conformance](https://github.com/atto-lang/atto-platform-conformance)

## Repository ownership and contribution routing

**Belongs here:** Deterministic AttoLang formatting rules, parser-compatible token/layout preservation, formatting golden fixtures and idempotence tests.

**Belongs elsewhere:** Parser/typechecker semantics belong in atto-source.* and atto-spec; VS Code/Sublime editor packaging belongs in atto-vscode/atto-sublime.

**Security and portability boundary:** Formatter may normalize whitespace but must not change tokens, ownership qualifiers, operators or program meaning. Require parse-roundtrip, negative and idempotence tests.

AttoLang is the canonical project name; new source, examples and documentation use `.atto` and the `atto-lang` repository organization. This README defines scope, not feature readiness.

**Acceptance:** name the exact source SHA/tree, runtime/toolchain, positive and negative checks and execution receipt before claiming support. Host-only tests and empty CI steps do not prove guest execution.

## Out-of-line constructor header whitespace (target v1)

The supported constructor *header* spellings `constructor (Counter)(int initial)`,
`constructor (Counter) (int initial)`, and `constructor(Counter) (int initial)`
are lexically identical. The bounded `normalize_callable_headers` pass now
canonicalizes **complete** `: self { ... }` out-of-line declarations to
`constructor (Counter)(int initial): self { ... }`. It preserves comments,
quoted text, inline `constructor(args)` class bodies, and malformed/incomplete
headers. Idempotence and lexical regression tests cover all three forms.

This is a source-only formatter change. The verified wrapper
`normalize_verified_callable_headers` continues to require the *real*
compiler to produce valid, **byte-identical** guest Wasm before admitting a
rewrite. No claim of class/struct constructor backend parity or state runtime
readiness follows from the lexical tests. Normative contract:
[atto-spec PR #98](https://github.com/atto-lang/atto-spec/pull/98).
Companion Rust frontend change: [atto-source.rs PR #354](https://github.com/atto-lang/atto-source.rs/pull/354).

## Ownership operation normalization (staged v1)

The limited src/ownership-operations.mjs pass preserves distinct ownership
spellings such as copy!! versus copy! !value, borrow! mut, freeze!, weak!,
pin! and drop!. It canonicalizes a recognized lifetime! binder to lt!
without touching quoted text, templates, comments or ambiguous member
syntax. It is **not** a full AttoLang parser/formatter.

The verified wrapper accepts a caller-provided *real guest compiler* and
refuses a rewrite unless both input variants generate identical WebAssembly.
Source-only tests of a stub compiler callback are contract tests, not real
guest-language evidence.

Run locally:
    node --test tests/ownership-operations.test.mjs

Audit follow-up atto-format#14 fixes a previously quadratic formatter
path on 60,000 repeated lifetime binders and adds six stress tests. Both
the lexical context scan and output edit assembly now use bounded linear
work; the 1 MiB source admission cap is unchanged.

Locally verified implementation Git blob:
bb98ca440b418521b38fcb835020d51c105fcf63

Locally verified new stress-test blob:
5bde556210c2ec790f038cd55881aada1d229a89

The Node 22 ownership suite passed **16 tests, 0 failed** locally using
the exact implementation and stress-test blobs; the existing baseline test
fixtures also exercised source/guest binary equivalence. A CI failure before
test execution is **not** a passed runner receipt. This does not establish JVM/LLVM/.NET
guest compiler parity or automatic formatting of unsupported grammar.
Related source and language PRs: atto-source.rs#344, atto-spec#92,
atto-borrow-checker.rs#43 and atto-platform-conformance#76.


## Spawn-effect callable headers (target-only)

The bounded callable normalizer now recognizes the **proposed** `spawns`
callable effect from [atto-spec #123](https://github.com/atto-lang/atto-spec/pull/123)
and canonicalizes `suspends spawns` / `spawns suspends` to
`susp spawns` when the header is lexically unambiguous. It does not
remove duplicate effects or grant actor-spawn capabilities. The real-compiler
verified rewrite remains fail-closed until a backend actually supports and
equivalently compiles both spellings. See `tests/spawns-effect.test.mjs`.
## Directional `>> =` binding canonicalization (candidate)

`src/directional-binding-equals.mjs` exports
`normalize_directional_binding_equals(source)`, a conservative lexical
normalizer for optional, whitespace-separated `=` after an authorized
directional `>>` binding:

```atto
nb stdio.in >> = Future<Result<Option<string>, IoError>> x
    |> |f| -> (await f)?
    >> = val Option<string> line;
```

The canonical target removes both redundant markers while preserving
`Result`, `Option`, ownership, suspension and evaluation order.
Contiguous `>>=`, arithmetic operations, comments, string literals,
nested-generic `>>` closers, and nonbinding assignment are not rewritten.
Backtick templates are rejected until a full interpolation-aware lexer exists
rather than risking an edit inside embedded source-like text.
This lexical pass is not a compiler or a static capability proof.

`src/verified-directional-binding-equals.mjs` exports
`normalize_verified_directional_binding_equals(source, compileGuest)`.
It returns a usable result **only if a real compiler returns identical
structurally valid guest Wasm bytes for the original and canonical sources**,
using `WebAssembly.validate` instead of trusting the magic header alone. Syntax-only
stdin/Future continuations are not yet guest-executable and therefore must
fail this admission gate until the ABI is implemented. The included
Node-only golden tests do not replace this compiler gate.

Language contract: atto-spec PR #32; staged compiler: atto-source.rs PR #206.
## Checked owned Dyn interface-erasure formatting (target v1)

Preserve the author-selected `Dyn<I>(take! owner)`, `(take! owner) as Dyn<I>`, `take! owner as Dyn<I>`, and `val Dyn<I> x = take! owner` spellings. Formatting MUST NOT synthesize or remove `take!`, forge a borrowed-to-owned conversion, or silently change cast precedence. The new `tests/checked_owned_dyn_as_roundtrip.rs` checks lexical preservation, comments/strings and idempotence. This is formatting source-test coverage, not executed compiler/guest runtime proof. Normative contract: [atto-spec checked owned Dyn erasure v1](https://github.com/atto-lang/atto-spec/blob/feat/checked-owned-dyn-as-v1/language/checked-owned-dyn-erasure-v1.md). Rust compiler draft: [#509](https://github.com/atto-lang/atto-source.rs/pull/509).

## Canonical spec consumer protocol

See [spec-rule-consumer-v1](docs/spec-rule-consumer-v1.md) and the [pinned consumer contract](contracts/spec-rule-consumer-v1.json). Host-only lexical safety checks do **not** establish Atto parser/semantic AST/guest parity; track rule IDs and refresh the pinned atto-spec revision before claiming conformance.

## Legacy provenance and transfer verification

The historical predecessor was `ores-truffle-oreslang/oreslang-format` (Oreslang / ores-lang; provenance only). Current AttoLang formatting belongs to [atto-format](https://github.com/atto-lang/atto-format.rs); use `atto` and `attoc` for developer and compiler entry points where implemented, and `.atto` for new source. This repository is maintained in `atto-lang`; matching names or imported history do not establish preserved numeric repository identity or code parity. Preserve working legacy `.ores` inputs and historical package/CLI aliases until compiler-backed replacements and consumers are verified. New source follows canonical `.atto` contracts.

Source formatting and tests for supported syntax belong here; type-checker implementation and hidden language changes do not. [atto-lang](https://github.com/atto-lang) maintains language, portable libraries and tooling; [atto-co](https://github.com/atto-co) separately governs commercial deployment, tenant infrastructure, identity, marketplace and billing. Any further original-ID transfer or commercial carve-out requires separate owner authorization and independent security review. This document authorizes no transfer or private-source mirror.

Before an authorized transfer, coordinate in [historical Oreslang migration issue #26](https://github.com/ores-truffle-oreslang/.github/issues/26) and review the authorized runbook. Record source/target administrators, numeric ID, exact SHA/tree, history, visibility, access, rulesets, open PRs/issues, releases, packages, consumers, CI/billing/runners, secrets, deploy keys, apps, webhooks, Pages and rollback ownership. Verify unchanged ID/history/tree and restored controls afterward; execute exact-head tests before changing consumers. Zero-step jobs are NOT_EXECUTED; host-only and source-free checks do not certify compiled guest execution or production capabilities.

## CLI crate layout

The shared formatter library remains at `src/lib.rs`. The single CLI implementation lives at `cli/src/main.rs`; the standalone `cli/Cargo.toml` exposes `atto-format`, `oresfmt`, and `oreslang-format`. Root Cargo targets retain the two historical executable names and reference the same implementation. Build the standalone CLI with `cargo build --manifest-path cli/Cargo.toml --locked`. Packaging metadata does not certify a release; MCP, agent, proto and formal directories are reserved. The existing browser Wasm implementation remains unchanged.

## CLI contract

Intended public command: `atto format`, with the Rust formatter maintained in this repository. The pinned v1 command inventory omits `format`; this is a documentation gap, not evidence of launcher registration. Preserve existing formatting modes and argument semantics; do not claim compiler-equivalent formatting without the real round-trip evidence documented above. Record the direct executable name and all actual options in component help; qualification must compare direct and launcher-mediated operations once routing exists.

### Specification and qualification

## Multiline actor pipelines, directional I/O and return shorthand

`oresfmt` and `oreslang-format` use the same formatter rules for `.atto`
source. A binding split after `=` can begin with `spawn`; continuation
stages introduced by `pipe` are indented one additional level:

```atto
pub fnc connect() -> int {
  val connection =
    spawn Producer()
      pipe spawn Transformer()
      pipe spawn Consumer();
  stdio.out << "ready";
  stdio.in >> val pending_line;
  ^ 42;
}
```

- `pipe` is the actor/stream/channel connection keyword. Formatting must
  preserve it, not rewrite it into `|>`, `<<`, or `>>`.
- `<<` and `>>` remain single operations on writable/readable endpoints.
  They can continue on the next physical line but do not create an
  ongoing `pipe` connection.
- `^` begins a return statement; like `return`, a safe complete expression
  without a semicolon receives one. Multiline operator continuations do
  **not** receive a premature terminator.
- Strings, nested generics, and comments containing these tokens remain
  opaque. Formatting is idempotent: `oresfmt --check` accepts its output.

These are **lexical formatting contracts only**. Acceptance, typechecking,
I/O effects, pipe interoperation and guest execution require backend-specific
compiler/runtime conformance tests; successful formatting does not prove them.

### Merged-grammar compatibility and security

The formatter also preserves multiline `^^` logical-XOR stages without
confusing them with the proposed single-`^` return form. The **current
merged Java and LLVM grammars still reject single `^`**, so return-shorthand
formatting is a forward-looking syntax contract, not executable language
support. This incompatibility needs a spec and backend-parser decision.

Source preflight rejects a 129th nested `/* ... */` comment (spec chapter 16,
Java/LLVM/.NET admission), raw ESC/DEL controls, and source-spoofing bidi
characters, including those embedded in comments or literals. Ordinary Unicode
and CRLF normalization remain supported.

See [the November 11–16 merged-PR audit](docs/RECENT_MERGE_FORMATTER_AUDIT_2026-11-16.md)
for upstream PRs, the identical Java `^^` source fixture and the additional
regression gates.

## Equality on primitives

`eq` compares values. `==` compares identity on objects, and compares values on
primitives because a primitive has no identity. The formatter therefore writes
`eq` for `==` and `neq` for `!=` when the comparison is known to be primitive,
and keeps the operator everywhere else:

| Source | Formatted | Why |
| --- | --- | --- |
| `items.size == 0` | `items.size eq 0` | A number or Boolean literal |
| `a != b` with `int a, int b` | `a neq b` | Declared primitive |
| `self.id == other.id` with field `int id` | `self.id eq other.id` | Declared primitive field |
| `a == b` with `User a, User b` | unchanged | Identity |
| `name == ""`, `left() == right()` | unchanged | Not known to be primitive |

One known operand is enough, because comparing a primitive with an object is a
type error. The formatter has no type checker, so it uses only declarations in
the same file and ignores a name that a pattern, lambda, import or untyped
binding might also introduce. Strings are never rewritten. The operators have
the same precedence, so no parentheses are added.

## Directional continuous pipelines and functional application

The formatter preserves four separate operators, with no implicit reversal,
canonical substitution, or conversion to one-shot I/O:

| Syntax | Meaning |
| --- | --- |
| `A pipe B` | One continuous directed connection from A to B |
| `A rpipe B` | One continuous directed connection from B to A |
| `value |> f` | One application of f to value |
| `f <| value` | The same one-value application, written in reverse order |

The two continuous chains below describe the same **dataflow direction**,
but the formatter retains their exact author-written stage order:

```atto
val forward =
  spawn Producer()
    pipe spawn Transformer()
    pipe spawn Consumer();

val reverse =
  spawn Consumer()
    rpipe spawn Transformer()
    rpipe spawn Producer();

readable pipe transform pipe writable;
writable rpipe transform rpipe readable;
```

For functional application, `value |> f` and `f <| value` do **not**
create or activate continuous stream/actor graphs. Both symbolic application
operators may end a physical line or begin a continuation line; comments,
quoted punctuation, generic closers and contextual method/variable names stay
untouched.

An inline buffered stream capture stage is preserved as an expression
inside its own parentheses, not converted to a disconnected assignment:

```atto
readable
  pipe transform
  pipe (let results: Stream<Output> = Stream.buffered<Output>(64));

(let results: Stream<Output> = Stream.buffered<Output>(64))
  rpipe transform
  rpipe readable;
```

The separate one-read/one-write operators `<<` and `>>` remain unchanged.
Unparenthesized `pipe`/`rpipe` mixing is disallowed by the proposed
compiler contract; formatting preserves such invalid source for diagnostics
rather than silently reversing or fixing it.

**Status:** [Atto spec PR #45](https://github.com/atto-lang/atto-spec/pull/45)
is a draft candidate, not a merged compiler/runtime capability. In particular,
this formatter does not prove typed endpoint roles, Stream ownership, atomic
activation, backpressure, graph lifecycle, or guest execution. These require
their own compiler-backed conformance tests.

See `tests/directional_pipe_rpipe_application.rs` for fixed-point
continuation tests and `tests/fixtures/directional-pipelines-v1.atto` for
the CLI parity corpus.

## ADT and modern callable syntax compatibility

The formatter also round-trips merged Java, .NET and Rust/Wasm ADT guest
fixtures for nominal enums, exhaustively matched Option/Result values,
nested Option<Result> values and the original negative compiler fixtures.
A formatter fixed point **does not** prove that an unsupported ADT variant,
actor payload, structural pattern or enum ABI executes in every backend.

For structural matches, the formatter distinguishes a brace-delimited record
pattern from its arm body, even when the pattern is followed by an explicit
binder and guard. It preserves rest wildcards and exact-value payload patterns.

For accepted out-of-line method syntax, the receiver in
`mtd (self: Type) method(args)` is not a method argument. Equivalent receiver
spellings normalize without dropping `mut self`; both brace bodies and
comma/end bodies retain their distinct delimiters and tail semantics.
The merged spec prefers `susp`, but legacy effect spellings are retained
until each compiler can accept the canonical form.

See [the detailed merged-PR ADT and callable audit](docs/RECENT_MERGE_FORMATTER_AUDIT_2026-11-16.md)
and the source regression suites `tests/adt_merge_window.rs` and
`tests/modern_callable_receivers.rs`.

## CLI

Candidate v1 sources: [commands](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/commands-v1.md), [dispatch](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/dispatch-v1.md), [manifest/distribution](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/cli-manifest-v1.md), [Rust repository layout](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/repository-layout-v1.md), [conformance](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/conformance-v1.md). These are contract requirements, not release evidence. The component owns its parser; generic dispatch preserves native arguments and structured stdout. Managed installation requires a reviewed exact-version catalog, verified artifacts and qualified direct/launcher operation tests; layout/help alone is not qualification. Record unsupported and not-executed cases explicitly.

### Detailed arguments and options

The merged [repository-local command reference](docs/CLI_REFERENCE.md) (PR #125) records source-observed arguments, options, and remaining qualification gaps. Keep it synchronized with the [central recovered command reference](https://github.com/atto-lang/atto-cli-spec.md/pull/6). Neither documentation nor layout alone establishes release or launcher qualification; do not independently redefine flag semantics.

<!-- atto-cli-bootstrap:begin -->

## AttoLang CLI component

Canonical AttoLang source formatter.

### Responsibilities

The installed binary is `oresfmt`; `oreslang-format` is also provided as an
alias. Directories are walked recursively and select `.atto` files plus legacy `.ores` files.
Filesystem arguments are parsed as native OS strings rather than forced through
UTF-8, and `--` terminates option parsing for dash-prefixed filenames.

### Command-line interface

Target launcher interface:

```bash
atto format --help
```

Command availability depends on implementation,
launcher registration and release qualification.

### Architecture requirements

- explicit symlink inputs are refused, symlinked parent-directory components are
  refused, and symlinks found during recursive walks are skipped rather than followed;
- after the full Git preflight, every file is re-read before the first write, and
  each target is revalidated again immediately before its own write; changed
  contents, leaf symlink substitutions, and symlinked-parent substitutions fail closed;
- write-safety override flags are rejected unless `--write` is active;
- writes stage bytes in a private exclusive same-directory temporary file, copy
  ordinary mode bits, then revalidate and rename into place; this avoids
  truncated sources on short writes and prevents changing hard-linked siblings;
- equivalent path spellings are processed once, and `--stdout` refuses
  explicit leaf or ancestor symlinks.

On Unix, atomic replacement also refuses files with setuid, setgid or sticky
permission bits or those whose owner/group cannot be preserved by staging.
On Linux, atomic `--write` now **refuses** a target when it has extended
attributes (including POSIX ACL xattrs) or when attribute inspection fails;
this is a fail-closed safeguard, **not** metadata preservation. On other
platforms, `--write` fails closed until metadata handling is validated.
Files are checked before any write and rechecked just before their rename.
All CLI source reads, including stdin, are bounded to **16 MiB** so
a growing file or an unbounded stream cannot exhaust memory. The formatted
output is subject to the same limit, preventing `--write` from producing
a source that the formatter would subsequently refuse to read. Oversized
inputs or outputs are rejected before any file in the write set is changed.

Linux source reads now open the parent directory one component at a time
without following ancestor symlinks, then open the regular-file leaf through
the pinned parent descriptor. Staging filenames have a fixed short prefix,
so long valid source filenames do not exceed filesystem basename limits.
On Linux, source-file reads use no-follow, nonblocking opens and verify
the opened file is regular before consuming content. This avoids blocking on
a FIFO/device substituted during a pathname race. The metadata inspector
uses the same nonblocking protection; symlink leaf substitutions are refused.

On Linux, a directory descriptor is opened component by component without
following symlinks. Exclusive staging, final source inspection, rename and
failed-stage cleanup use descriptor-relative operations. The parent inode
is checked before staging and rename, and the containing directory is
synchronized after replacement. Temporary-file extended attributes, including
inherited ACLs, are checked both before writing contents and before rename.
An advisory nonblocking parent-directory lock prevents cooperating Oresfmt
processes from rewriting the same directory at once; **unrelated programs
need not respect this lock**. On recoverable failures before rename, cleanup
only removes a staging entry whose inode still matches the formatter's
original temporary file; a substituted entry is left untouched. After a
successful rename, a directory-sync failure reports the already-committed
replacement and never attempts cleanup of the former staging basename.
Inode verification and unlink remain separate filesystem operations, so
hostile concurrent substitution is not fully prevented.

These measures reduce pathname redirection, but do not make a multi-file
transaction: a hostile process can still move a pinned directory or replace
the leaf between the final check and rename. A crash may leave a staging file,
and crash durability depends on the filesystem. This is not a hostile-filesystem
sandbox; only use `--write` on reviewed trusted local worktrees.
CI/source repository integration must use `--stdout` or `--check`.
- All user-facing executables must be written in Rust.
- Use flags-2-env for command-line argument parsing.
- Maintain a versioned .cli-flags.toml.
- Use atto-cli-core.rs for shared CLI infrastructure.
- Support independent installation and versioning.
- Support delegation from the canonical atto launcher.
- Preserve argument ordering, boundaries and exit codes.
- Do not require Python for CLI execution.
- Preserve explicit error handling.
- Reject unsupported operations instead of silently succeeding.

### Installation and distribution

Qualified components should support:

- Atto managed component catalogs.
- Versioned HTTPS release archives.
- Homebrew, where an approved package exists.
- Local Rust source builds.

Installation instructions must distinguish available
release channels from planned distribution methods.

### Testing and conformance

Maintain appropriate:

- Rust unit tests.
- Integration tests.
- CLI argument parsing tests.
- Positive and negative acceptance tests.
- Property-based tests.
- Direct executable conformance tests.
- Launcher-mediated conformance tests.
- Cross-backend equivalence tests.
- Formal models and verification where applicable.

Tests must distinguish:

- PASSED
- FAILED
- UNSUPPORTED
- NOT_EXECUTED
- INCONCLUSIVE

A source-only check, skipped test or zero-step CI
workflow does not establish executable conformance.

### Repository metadata

| Property | Desired value |
| --- | --- |
| Repository | atto-lang/atto-format.rs |
| Language | Rust |
| Category | formatter |
| Homepage | https://atto-lang.github.io |
| Topics | atto-lang, rust, cli, developer-tools, formatter |

### Related repositories

- [AttoLang](https://github.com/atto-lang)
- [atto-cli](https://github.com/atto-lang/atto-cli)
- [atto-cli-core.rs](https://github.com/atto-lang/atto-cli-core.rs)
- [atto-spec](https://github.com/atto-lang/atto-spec)
- [atto-cli-spec.md](https://github.com/atto-lang/atto-cli-spec.md)
- [atto-cli-conformance](https://github.com/atto-lang/atto-cli-conformance)
- [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance)
- [atto-tooling-conformance](https://github.com/atto-lang/atto-tooling-conformance)
- [atto-formal-verification](https://github.com/atto-lang/atto-formal-verification)
- [flags-2-env](https://github.com/flags-2-env/flags-2-env)

### Implementation status

Consult the repository implementation, exact-commit
test evidence and qualified release catalog.

This documentation does not independently establish
feature availability or backend parity.

Snapshot inventories and streamed SHA-256 digests reject source or auxiliary
file additions, replacements, deletions, and persistent content changes in
either comparison tree. Formatted source content is fixed before compiler
admission and must remain unchanged afterward; compiler side effects cannot
quietly become acceptance evidence. `--jobs` and `--timeout` must be
positive. Run compiler commands only in an isolated, trusted environment:
the harness is evidence collection, not a general untrusted-code sandbox.
This is still parse/typecheck admission evidence only, not exact-head compiler
execution certification, semantic AST equivalence, or cross-backend guest
parity.

```bash
scripts/check_formatter_acceptance_delta.py \
  --formatter target/release/oresfmt \
  --compiler 'java=java -cp CLASSPATH dev.oreslang.launcher.OresMain --check {source}' \
  --compiler 'llvm=PATH/TO/oreslang-llvmc {source}' \
  --corpus ../oreslang-source.java --corpus ../oreslang-source.llvm
```

This is parse/typecheck admission evidence for the exact compiler builds
used, not guest execution parity and not semantic AST equivalence.

## SHA-pinned compiler-tip CLI audit

The read-only `scripts/audit_compiler_tip_formatter.py` checks every Git-tracked
`.atto` and `.ores` file across five SHA-pinned compiler worktrees for
successful formatting, byte-for-byte idempotence and no source mutation.
`oresfmt --check` reports all syntax rejections on mixed-source trees.
See [the compiler-tip audit contract](docs/COMPILER_TIP_FORMAT_AUDIT.md).
**This does not certify compiler admission, AST equivalence or guest execution.**
The real-compiler acceptance differential above is a separate mandatory gate.

## Why no configuration?

AttoLang should have one mechanically enforceable source style. This avoids
project-specific formatter drift and gives compiler diagnostics, generated
code, examples, editor integrations, and code review the same layout contract.

## Exception effect annotations (staged grammar)

Proposed optional postfix annotations for named functions and methods
are `throws(ErrorType)`, `raises(ErrorType)`, and `panics(ErrorType)`.
The formatter has round-trip preservation tests for these signatures;
preservation does **not** mean that either production compiler accepts
or executes the grammar. These three effects remain semantically distinct:
ordinary catch/trap may handle throw; raise bypasses them and may reach
a direct deferred recover; actor panic bypasses all local handlers and
goes to supervisor CONTROL.

A separate initial advisory checker is provided by
`oreslang-test.cli --effects`. Integration with formatter diagnostics,
complete callable-effect inference and LSP quick fixes remains pending.
See the proposed shared contract in oreslang-common-source.

## Optional `mtd` migration

The Java compiler accepts both bare instance methods and the contextual `mtd`
prefix in class/actor bodies. The formatter preserves either by default.
Use `oresfmt --insert-mtd --stdout path/to/file.atto` to preview an explicit
method-introducer migration, or `oresfmt --insert-mtd --write path/to/file.atto`
(with the normal write-safety policy) to apply it. The same switch works with
`--check` and stdin. It does not convert static `fnc`, top-level `fnc`,
constructors, or nested callable bodies. Both `foo(): void {}` and
`foo() -> void :: ... end` remain valid regardless of marker.

The ordinary `format_source` API keeps existing default formatting.
Library callers that explicitly want the marker can use
`format_source_with_mtd`. Migration is idempotent and preserves existing
explicit `mtd` and `method` declarations.

## Experimental compiler analysis adapter

`oresfmt --analyze src/` delegates each selected `.atto` (canonical) or
legacy `.ores` file to `ORESLANG_BIN --analyze FILE` without rewriting the
source. Set `ORESLANG_BIN` **explicitly** to a compiler supporting this flag;
there is no implicit `oreslang-core` fallback. It is **not** an effect inference implementation and it is **not yet
verified against a production compiler**: current Java/GraalVM and LLVM
compiler entrypoints must implement and validate a compatible `--analyze`
contract before this mode can be promoted. LLVM draft PR #1373 implements a
restricted native-subset experimental contract; Java/GraalVM parity is pending. A missing/incompatible compiler
fails rather than silently falling back to formatting or a lexical scan.
Delegated analysis exit codes preserve the versioned compiler outcome:
`0` means all inputs completed an explicitly supported analysis,
`2` means at least one inconclusive input and no other failures, and
`1` means any source/compiler/process failure. For multiple files,
failure takes precedence over inconclusive; neither becomes success.
Each inconclusive input is named on stderr. A missing or unrunnable compiler,
an invalid analysis setting, or a path that selects no source also exits `1`, so
`2` can never mean nothing was analyzed. Invalid command-line arguments still
exit `2` as usage errors before analysis starts, and print no inconclusive line.
Exit `0` and `2` only count when the compiler's stdout has a line starting with
`ORES-ANALYZE-V0` and a tab. Without that record the file fails, because a compiler
that rejects `--analyze` usually exits `2` and any program can exit `0`.
This exit convention is experimental until verified against actual
compiler binaries.

For immediate advisory diagnostics on explicit `throw`, `raise`, `panic`,
and declaration markers, use the independent
`atto test --effects --file src/example.atto` command in
`oreslang-test.cli`. That scanner is lexical and does not prove transitive
effects or guest runtime behavior. Future compiler diagnostics must distinguish
an unsupported/unknown effect from a certified safe result.

The formatter preserves exception effect signatures and deferred `recover()`
and never inserts/invents effect declarations. A caller's
`unchecked call()` form is preserved unchanged; it is not a security
or runtime-failure bypass.

A bare `ORESLANG_BIN` searches only absolute `PATH` entries. The selected
compiler cannot resolve to this formatter, including through a symlink.
`ORESFMT_ANALYZE_ACTIVE` prevents recursive invocation through wrappers.
The compiler receives closed stdin, and a per-file timeout of
`ORESFMT_ANALYZE_TIMEOUT_SECS` (default 300 seconds; range 1–86400).
On Unix the selected compiler starts in a dedicated process group, and timeout
termination signals that group before reaping the direct child. Ordinary
descendants in that group are covered; descendants escaping into another
session/process group cannot be contained by this adapter. Windows currently
terminates only the direct child. Do not run untrusted compiler binaries or
treat this adapter as a sandbox. At most 512 files may be selected. Exit 0 means the explicitly selected
compiler returned 0 on every file; exit 1 represents compiler-reported
rejection, and exit 2 represents unsupported/inconclusive analysis, timeout,
child termination, or invalid configuration. None of these exit codes is a
full-language purity or runtime-effect proof. Analysis never rewrites source.
On Unix, each analyzer runs in its own process group, and a timeout sends
`SIGKILL` to **that process group** before reaping the direct child. Ordinary
background shell children in that group are terminated; children that detach
into another group/session can escape and are **not guaranteed contained**.
On Windows, the direct child alone is terminated; a job-object implementation
is still required for descendant cleanup. Do not use untrusted compiler
binaries or rely on this adapter as an OS sandbox. Analysis failures produce nonzero status and no source rewrites.

## Type-first callable `begin/end` formatting (draft)

The formatter supports return-type-first callables with either the contiguous
ASCII `<-` delimiter or the Unicode U+2022 `•` delimiter:

```atto
fnc int <- answer()
begin
  if ready then
    return 42;
  else
    return 0;
  fi
end.
```

Unbraced `end` bodies work with or without `begin`. `end`, `end.`, and
`end;` are preserved. Indentation is **two spaces per block**, and comments,
strings, plus `then/fi` and nested `match/end` structures remain distinct.

For this **new type-first style only**, a directly contained class/actor
instance method written with `fnc` is emitted with `mtd`.
Existing legacy method formatting remains unchanged; top-level functions and
`static fnc` are never changed to `mtd`. The compiler must admit the syntax
before these formatter transformations can be considered language-wide parity.

## Canonical rule-registry consumer

[Atto specification alignment](docs/ATTO_SPEC_ALIGNMENT_V1.md) and [pinned consumer contract](contracts/v1/atto-spec-consumer-v1.json) describe how the historical formatter must follow the canonical atto-spec rules and coordinate with [atto-format](https://github.com/atto-lang/atto-format.rs). The added Rust checks are host-only; semantic AST and cross-backend guest parity remain unexecuted.


<!-- atto-cli-bootstrap:end -->

