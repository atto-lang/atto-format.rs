//! `async` is an alias of `susp`; the formatter writes `susp`
//! (atto-spec decision 2026-12-31).
use oreslang_format::format_source;

fn header(source: &str) -> String {
    let once = format_source(source).unwrap();
    assert_eq!(once, format_source(&once).unwrap(), "{source}");
    once.lines().next().unwrap().to_owned()
}

#[test]
fn callable_modifiers_become_susp() {
    for (source, expected) in [
        (
            "async fnc f(): int {\n  return 1;\n}\n",
            "susp fnc f() -> int {",
        ),
        (
            "fnc pub async f(): int {\n  return 1;\n}\n",
            "pub susp fnc f() -> int {",
        ),
        (
            "trap async fnc f(): int {\n  return 1;\n}\n",
            "susp trap fnc f() -> int {",
        ),
        (
            "pub async routine f(): void {\n  return;\n}\n",
            "pub susp routine f() -> void {",
        ),
        (
            "actor pub fnc async f(): int {\n  return 1;\n}\n",
            "pub susp actor fnc f() -> int {",
        ),
        (
            "async fnc int f(int x) {\n  return x;\n}\n",
            "susp fnc int f(int x) {",
        ),
    ] {
        assert_eq!(header(source), expected, "{source}");
    }
}

#[test]
fn methods_become_susp_but_a_method_named_async_keeps_its_name() {
    let source = "define class C as\n  let int async = 1;\n  pub async load(): int {\n    return 1;\n  }\n  async pick<T>(T x): T {\n    return x;\n  }\n  async [Symbol.asyncIterator](): int {\n    return 1;\n  }\n  async(): int {\n    return 1;\n  }\nend\n";
    let got = format_source(source).unwrap();
    for expected in [
        "  let int async = 1;",
        "  pub susp load() -> int {",
        "  susp pick<T>(T x) -> T {",
        "  susp [Symbol.asyncIterator]() -> int {",
        "  async() -> int {",
    ] {
        assert!(
            got.lines().any(|line| line == expected),
            "{expected}\n{got}"
        );
    }
    assert_eq!(got, format_source(&got).unwrap());
}

#[test]
fn a_function_named_async_keeps_its_name() {
    assert_eq!(
        header("pub fnc async(int x): int {\n  return x;\n}\n"),
        "pub fnc async(int x) -> int {"
    );
}

#[test]
fn text_generators_and_invalid_combinations_are_left_alone() {
    for source in [
        "// async fnc f(): int\n",
        "val string s = \"async fnc f(): int\";\n",
        "async type Alias = int;\n",
        "async generator fnc f(): int {\n  yield 1;\n}\n",
        "async gen* f(): AsyncIterator<int> {\n  yield 1;\n}\n",
        "async susp fnc f() -> int {\n  return 1;\n}\n",
        "async async fnc f() -> int {\n  return 1;\n}\n",
    ] {
        assert_eq!(header(source), source.lines().next().unwrap());
    }
}
