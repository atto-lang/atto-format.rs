use oreslang_format::format_source;
#[test]
fn compact_bang_keywords_are_not_silently_repaired() {
    for keyword in ["trap!", "throw!", "raise!", "panic!", "copy!", "copy!!",
        "take!", "borrow!", "share!", "pin!", "drop!", "pipe!", "rpipe!", "stop!", "expand!", "regex!"] {
        for tail in ["value", "(42)", "/*comment*/ value", "\u{a0}value"] {
            let source = format!("fnc f(): int {{\n return {keyword}{tail};\n}}\n");
            let error = format_source(&source).expect_err(&source);
            assert!(error.message().contains("E_BANG_KEYWORD_WHITESPACE"), "{source}: {error}");
        }
    }
}
#[test]
fn spaced_keyword_and_opaque_text_are_not_rejected() {
    let source = "fnc f(): int {\n // trap!(42)\n val text = \"copy!!value\";\n return trap! (42);\n}\n";
    let out = format_source(source).unwrap();
    assert!(out.contains("trap! (42)"), "{out}");
    assert!(out.contains("// trap!(42)"));
    assert!(out.contains("\"copy!!value\""));
}

#[test]
fn compact_bang_with_unicode_identifier_suffix_is_not_repaired() {
    let source = "fnc f(): int {\n return copy!eqé;\n}\n";
    let error = format_source(source).expect_err("compact Unicode operand must not be repaired");
    assert!(error.message().contains("E_BANG_KEYWORD_WHITESPACE"), "{error}");
}

#[test]
fn regex_pattern_arms_round_trip() {
    let src = include_str!("fixtures/regex-pattern.atto");
    let out = format_source(src).unwrap();
    assert_eq!(out, format_source(&out).unwrap());
    for token in ["regex! negative", "regex! digits", "ps[2] -> 42", "p -> 7", "Regex(\"[0-9]+\")"] {
        assert!(out.contains(token), "{out}");
    }
}

#[test]
fn regex_bang_is_contextual_and_opaque_in_comments_and_literals() {
    let src = "// regex!bad\nconst Regex digits = Regex(\"regex!bad\");\nconst Pattern p = regex! digits;\n";
    let out = format_source(src).unwrap();
    assert_eq!(out.matches("regex!bad").count(), 2);
    assert!(out.contains("regex! digits"));
    for op in ["!=", "!eq"] {
        let source = format!("fnc f(int regex): bool {{ return regex{op} 1; }}\n");
        format_source(&source).unwrap();
    }
}

#[test]
fn lifetime_binders_are_never_calls() {
    for keyword in ["lt!", "lifetime!"] {
        for gap in ["", " ", "\t", "\n  ", "/* gap */", " /* a /* b */ c */ ", " // gap\r\n "] {
            let src = format!("fnc f(): int {{\n  {keyword}{gap}(line, result);\n  return 42;\n}}");
            let err = format_source(&src).expect_err(&src);
            assert!(err.message().contains("E_LIFETIME_CONTEXT"), "{err}");
        }
        let src = format!(
            "fnc get<T, {keyword} a>(Borrow<T, lt=a> x) -> Borrow<T, lt=a> {{\n  // lt!(x, result)\n  val s = \"lifetime! (x, result)\";\n  return x;\n}}"
        );
        let out = format_source(&src).unwrap();
        assert!(out.contains("lt=a"));
        assert!(out.contains("// lt!(x, result)"));
        assert!(out.contains("\"lifetime! (x, result)\""));
        assert_eq!(format_source(&out).unwrap(), out);
    }
}

#[test]
fn lifetime_binder_needs_a_separator_before_a_comment() {
    for marker in ["lt!", "lifetime!"] {
        for gap in ["", "/* gap */", "// gap\n", "\u{a0}"] {
            let source = format!("fnc f<{marker}{gap}a>(): int {{ return 42; }}\n");
            let err = format_source(&source).unwrap_err();
            assert!(err.message().contains("E_BANG_KEYWORD_WHITESPACE"), "{source}: {err}");
        }
        let valid = format!("fnc f<{marker} /* (origin) */ a>(): int {{ return 42; }}\n");
        let formatted = format_source(&valid).unwrap();
        assert!(formatted.contains("/* (origin) */ a"));
        assert_eq!(format_source(&formatted).unwrap(), formatted);
    }
}

#[test]
fn lifetime_alias_is_canonical_only_in_generic_binders() {
    let source = r#"define class Item as pub let int value = 21; end
fnc get<T, lifetime! a>(Borrow<T, lt=a> x): Borrow<T, lt=a> {
  // get<T, lifetime! a>
  val s = "get<T, lifetime! a>";
  return x;
}
"#;
    let out = format_source(source).unwrap();
    assert!(out.contains("fnc get<T, lt! a>"), "{out}");
    assert!(out.contains("// get<T, lifetime! a>"));
    assert!(out.contains("\"get<T, lifetime! a>\""));
    assert_eq!(format_source(&out).unwrap(), out);
}

#[test]
fn compact_nested_owner_closes_before_borrowed_return() {
    let src = "define class Child as pub let int value = 21; end\n\
               define class Parent as pub let Child child = new Child(); end\n\
               fnc view(Parent p): Borrow<Child> { return p.child; }\n";
    let formatted = format_source(src).unwrap();
    assert_eq!(format_source(&formatted).unwrap(), formatted);
    assert!(formatted.contains("new Child(); end"));
    assert!(format_source(&src.replace("Parent as pub let Child child = new Child(); end", "Parent as\n  pub let Child child = new Child();")).is_err());
}

#[test]
fn compact_constructor_field_closes_before_borrowed_return() {
    for qualifier in ["let", "let mut", "val", "val mut"] {
        let field = format!("pub {qualifier} Child child;");
        let src = format!(
            "define class Child as pub let int value = 21; end\n\
             define class Parent as {field} end\n\
             fnc child(Parent p): Borrow<Child> {{ return p.child; }}\n"
        );
        let out = format_source(&src).unwrap();
        assert!(out.contains(&format!("{field} end\nfnc child")), "{out}");
        assert_eq!(format_source(&out).unwrap(), out);
        assert!(format_source(&src.replace(&format!("{field} end"), &field)).is_err());
    }
    for malformed in ["let mut child;", "let Child child", "let Child ;", "let Child bad-name;"] {
        let src = format!("define class Parent as pub {malformed} end\n");
        assert!(format_source(&src).is_err(), "{src}");
    }
}
