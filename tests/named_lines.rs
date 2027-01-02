use oreslang_format::format_source;

#[test]
fn named_calls_preserve_item_boundaries_and_literal_bytes() {
    for call in [
        r#"connect host: "api.com" port: 443"#,
        r#"connect host="api.com" port=443"#,
        r#"connect host: "a: b=1" :port"#,
        r#"connect "api.com" :port"#,
        "connect :host :port",
        "connect :host port=443 // payload",
    ] {
        let source = format!("pub fnc main(): int {{\n  return {call}\n}}\n");
        let once = format_source(&source).unwrap();
        assert!(once.contains(call), "{once}");
        assert_eq!(once, format_source(&once).unwrap());
    }
}

#[test]
fn aligned_arguments_remain_one_call() {
    let once = format_source("pub fnc main(): int {\n return connect\n    :host\n    port=443\n}\n").unwrap();
    assert!(once.contains("  return connect\n    :host\n    port=443\n"), "{once}");
    assert_eq!(once, format_source(&once).unwrap());
}
