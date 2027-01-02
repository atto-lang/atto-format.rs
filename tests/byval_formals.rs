use oreslang_format::format_source;

#[test]
fn byval_formals_round_trip_without_changing_loan_or_binding() {
    for (formal, root) in [
        ("byval Point p", "p"),
        ("rebind byval Point p", "p"),
        ("Point byval", "byval"),
        ("byval byval p", "p"),
    ] {
        let source = format!("fnc read({formal}): u64 {{ return {root}.x; }}");
        let once = format_source(&source).unwrap();
        assert!(once.contains(&format!("read({formal})")), "{once}");
        assert!(once.contains(&format!("return {root}.x;")), "{once}");
        assert_eq!(format_source(&once).unwrap(), once);
    }
}

#[test]
fn conditional_rebind_preserves_imperative_do_and_transfer() {
    let source = "fnc choose_x(u64 flag, rebind byval Point p, byval Point next): u64 {
        if flag eq 1 do
            set p <- next;
        fi
        return p.x;
    }";
    let once = format_source(source).unwrap();
    assert!(once.contains("rebind byval Point p"), "{once}");
    assert!(once.contains("if flag eq 1 do"), "{once}");
    assert!(once.contains("set p <- next;"), "{once}");
    assert_eq!(format_source(&once).unwrap(), once);
}

#[test]
fn call_operators_are_never_formal_modifiers() {
    for op in [
        "borrow!",
        "borrow! mut",
        "take!",
        "share!",
        "copy!",
        "copy!!",
    ] {
        for formal in [
            format!("{op} Point p"),
            format!("p: {op} Point"),
            format!("byval {op} Point p"),
        ] {
            let src = format!("fnc inspect({formal}): int {{ return p.x; }}");
            assert!(
                format_source(&src)
                    .expect_err(&src)
                    .message()
                    .contains("E_SIGNATURE")
            );
        }
    }
    for modifier in ["", "mut ", "rebind ", "rebind mut "] {
        let src = format!("fnc read({modifier}Point p): int {{ return inspect(borrow! p); }}");
        let once = format_source(&src).unwrap();
        assert!(once.contains("inspect(borrow! p)"));
        assert_eq!(format_source(&once).unwrap(), once);
    }
}
