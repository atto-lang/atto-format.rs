//! Owner-directed invocation acceptance tests. These intentionally remain
//! active (not ignored): failures identify implementation work still needed.
use oreslang_format::format_source;

fn wrapped(statement: &str) -> String {
    format!("fnc run() -> void {{\n{statement}\n}}\n")
}

#[test]
fn marker_free_invocations_preserve_style_and_are_idempotent() {
    for statement in [
        "foo 4, 5, 8;",
        "foo.call 4, 5, 8;",
        "let result = foo 4, 5, 8;",
        "foo x: 4, y: 5;",
        "foo<int> 4, 5;",
        "foo 4, (bar 5, 6), 8;",
        "foo(4, (bar 5, 6), 8);",
        "let result = (foo 4, 5, 8) + 10;",
        "foo \"a; b\", 5;",
        "foo 4, /* ; */ 5;",
    ] {
        let formatted = format_source(&wrapped(statement)).expect(statement);
        assert!(formatted.contains(statement), "style changed: {formatted}");
        assert_eq!(format_source(&formatted).unwrap(), formatted);
    }
}

#[test]
fn multiline_invocation_requires_real_terminator() {
    let src = wrapped("foo.call\n  4,\n  5,\n  8;");
    let formatted = format_source(&src).unwrap();
    assert!(formatted.contains("foo.call"));
    assert!(formatted.contains("8;"));
    assert_eq!(format_source(&formatted).unwrap(), formatted);
    assert!(format_source(&wrapped("foo.call\n  4,\n  5,\n  8")).is_err());
}

#[test]
fn unterminated_bare_call_is_not_silently_repaired() {
    for statement in [
        "foo 4, 5",
        "foo.call 4, 5",
        "let result = foo 4, 5",
        "foo 4, 5 // ;",
        "foo 4, 5\nbar 8;",
    ] {
        assert!(
            format_source(&wrapped(statement)).is_err(),
            "accepted missing terminator: {statement}"
        );
    }
    assert!(format_source("foo 4, 5").is_err());
}

#[test]
fn ambiguous_nested_bare_calls_are_rejected() {
    for statement in ["foo bar 4, 5;", "foo(bar 4, 5);", "foo 4,, 5;"] {
        assert!(
            format_source(&wrapped(statement)).is_err(),
            "accepted ambiguous or malformed call: {statement}"
        );
    }
}

#[test]
fn ordinary_syntax_is_not_mistaken_for_bare_invocation() {
    for statement in [
        "foo();",
        "let callback = foo;",
        "let callback = obj.foo;",
        "let result = foo + 4;",
        "const int value = 4;",
        "// foo 4, 5",
        "let text = \"foo 4, 5\";",
    ] {
        let formatted = format_source(&wrapped(statement)).expect(statement);
        assert_eq!(format_source(&formatted).unwrap(), formatted);
    }
}
