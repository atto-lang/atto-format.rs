//! `==` and `!=` become `eq` and `neq` only in comparisons proven primitive.
//! On objects `==` is identity, so rewriting it would change the program.
use oreslang_format::{format_source, is_formatted};

/// Format a callable body, checking that a second pass changes nothing.
fn body(parameters: &str, body: &str) -> String {
    file(&format!("fnc check({parameters}) -> bool {{\n{body}\n}}\n"))
}

fn file(source: &str) -> String {
    let once = format_source(source).unwrap_or_else(|error| panic!("{error}\n{source}"));
    assert_eq!(format_source(&once).unwrap(), once, "not idempotent");
    assert!(is_formatted(&once).unwrap());
    once
}

fn rewrites(parameters: &str, expression: &str, expected: &str) {
    let output = body(parameters, &format!("return {expression};"));
    assert!(
        output.contains(&format!("return {expected};")),
        "{expression}: {output}"
    );
}

fn keeps(parameters: &str, expression: &str) {
    rewrites(parameters, expression, expression);
}

#[test]
fn literals_prove_a_comparison() {
    for (from, to) in [
        ("x == 0", "x eq 0"),
        ("0 != x", "0 neq x"),
        ("x == -1", "x eq -1"),
        ("x == 0xff", "x eq 0xff"),
        ("x == 1_000", "x eq 1_000"),
        ("x == 1.5", "x eq 1.5"),
        ("x == 1e-9", "x eq 1e-9"),
        ("ready(x) == false", "ready(x) eq false"),
        ("items.size != 0", "items.size neq 0"),
        ("items[2] == 7", "items[2] eq 7"),
        ("x==0", "x eq 0"),
        ("items.get(0)!=-1", "items.get(0) neq -1"),
    ] {
        rewrites("", from, to);
    }
}

#[test]
fn every_primitive_type_and_declaration_form_is_recognized() {
    for ty in [
        "bool", "boolean", "int", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "uint",
        "bigint", "float", "f32", "f64", "decimal", "char",
    ] {
        rewrites(&format!("{ty} a, {ty} b"), "a == b", "a eq b");
        rewrites(&format!("a: {ty}, b: {ty}"), "a != b", "a neq b");
    }
    for declaration in [
        "int n = f();",
        "val int n = f();",
        "val n: int = f();",
        "val n = 4;",
        "let n = 2 * (3 + 4);",
    ] {
        let output = body("", &format!("{declaration}\nreturn other() == n;"));
        assert!(output.contains("other() eq n"), "{declaration}: {output}");
    }
}

#[test]
fn objects_strings_and_unproven_operands_keep_identity() {
    for (parameters, expression) in [
        ("User a, User b", "a == b"),
        ("User a, User b", "a != b"),
        ("Array<int> a, Array<int> b", "a == b"),
        ("a: Array<int>, b: Array<int>", "a == b"),
        ("int[] a, int[] b", "a == b"),
        ("Option<int> a, Option<int> b", "a == b"),
        ("String a, String b", "a == b"),
        ("String a", "a == \"0\""),
        ("", "a == b"),
        ("", "left() == right()"),
        ("User a, User b", "a.owner == b.owner"),
        ("int n", "n.boxed() == other"),
        ("int n", "xs[n] == ys[n]"),
        ("int n", "wrap(n) == wrap(n)"),
        ("User self_, User b", "self == b"),
    ] {
        keeps(parameters, expression);
    }
}

#[test]
fn a_union_with_an_object_is_not_primitive() {
    let output = body(
        "",
        "val a: int | User = f();\nval b: int | User = f();\nreturn a == b;",
    );
    assert!(output.contains("return a == b;"), "{output}");
}

#[test]
fn expressions_over_primitives_are_primitive() {
    for (from, to) in [
        ("other() == a + 1", "other() eq a + 1"),
        ("(a * b - 1) == other()", "(a * b - 1) eq other()"),
        ("(a < b) != other()", "(a < b) neq other()"),
        ("!(a < b) == other()", "!(a < b) eq other()"),
        (
            "a == other() && b != other()",
            "a eq other() && b neq other()",
        ),
    ] {
        rewrites("int a, int b", from, to);
    }
    // The result type of integer division depends on the language profile, and
    // `+` with an unknown operand can be an overload on objects.
    keeps("int a, int b", "a / b == other()");
    keeps("int a", "a + other() == other()");
}

#[test]
fn one_file_can_mix_both_meanings() {
    let output = body(
        "User a, User b, int n",
        "return a == b && n == 0 || a != b;",
    );
    assert!(
        output.contains("return a == b && n eq 0 || a != b;"),
        "{output}"
    );
}

#[test]
fn same_precedence_needs_no_parentheses() {
    // `a == b == true` is `(a == b) == true`: only the outer one is proven.
    rewrites("User a, User b", "a == b == true", "a == b eq true");
    rewrites("", "0 == b == c", "0 eq b == c");
}

#[test]
fn a_name_that_may_be_rebound_is_not_proof() {
    for source in [
        // Shadowed by an object, or by an initializer of unknown type.
        "fnc f(int x) -> bool {\nreturn true;\n}\nfnc g(User x, User y) -> bool {\nreturn x == y;\n}\n",
        "fnc f(int x) -> bool {\nif c() then\nval x = load();\nreturn x == y;\nfi\nreturn true;\n}\n",
        // Pattern, lambda, loop, destructuring and import bindings.
        "fnc f(int x) -> bool {\nval g = |x| -> x == y;\nreturn true;\n}\n",
        "fnc f(int x) -> bool {\nfor x in users do\nif x == y then\nreturn true;\nfi\ndone\nreturn false;\n}\n",
        "fnc f(int x) -> bool {\nval (x, z) = pair();\nreturn x == y;\n}\n",
        "import {x} from 'users';\nfnc f(int x) -> bool {\nreturn true;\n}\nfnc g() -> bool {\nreturn x == y;\n}\n",
        // Declared only in another callable.
        "fnc f(int x) -> bool {\nreturn true;\n}\nfnc g() -> bool {\nreturn x == y;\n}\n",
    ] {
        let output = file(source);
        assert!(output.contains("x == y"), "{output}");
    }
}

#[test]
fn fields_are_resolved_in_their_own_type() {
    let source = "define class Row as\n  pub int id = 0;\n  pub User owner;\n\n  pub same(Row other): bool {\n    return self.id == other.id && self.owner == other.owner;\n  }\nend\n\ndefine class Link as\n  pub User target;\n\n  pub same(Link other): bool {\n    return self.id == other.id;\n  }\nend\n";
    let output = file(source);
    assert!(
        output.contains("self.id eq other.id && self.owner == other.owner"),
        "{output}"
    );
    assert!(output.contains("return self.id == other.id;"), "{output}");
}

#[test]
fn comments_strings_and_other_operators_are_untouched() {
    let output = body(
        "int x",
        "// x == 0\n/* x != 0 /* x == 0 */ */\nval text = \"x == 0\";\nval other = `x != 0`;\nreturn x == 0;",
    );
    for kept in [
        "// x == 0",
        "/* x != 0 /* x == 0 */ */",
        "\"x == 0\"",
        "`x != 0`",
        "return x eq 0;",
    ] {
        assert!(output.contains(kept), "{kept}: {output}");
    }
    for operator in ["<=", ">=", "=:="] {
        keeps("int x", &format!("x {operator} 0"));
    }
}

#[test]
fn comparisons_split_across_lines_keep_their_layout() {
    let symbol = "fnc check(User a, User b) -> bool {\n  return a ==\n    b;\n}\n";
    assert_eq!(file(symbol), symbol);
    let output = file("fnc check(int a, int b) -> bool {\n  return a ==\n    b;\n}\n");
    assert_eq!(
        output,
        "fnc check(int a, int b) -> bool {\n  return a eq\n    b;\n}\n"
    );
    let output = file(
        "fnc check(int a, int b) -> bool {\n  val bool same = a !=\n    b;\n  return same;\n}\n",
    );
    assert!(output.contains("same = a neq\n    b;"), "{output}");
}
