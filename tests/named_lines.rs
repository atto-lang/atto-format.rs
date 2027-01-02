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

#[test]
fn leading_expressions_and_constructors_keep_their_boundaries() {
    for call in [
        "connect hostname :port",
        "connect getHost() port=443",
        "combine a + 1 b: 2",
        "new Counter start=42",
        "Counter::new :start",
    ] {
        let source = format!("pub fnc main(): int {{\n  return {call}\n}}\n");
        let once = format_source(&source).unwrap();
        assert!(once.contains(&format!("{call}\n")), "{once}");
        assert_eq!(once, format_source(&once).unwrap());
    }
}

#[test]
fn colon_mode_changes_only_named_labels() {
    use oreslang_format::format_source_with_named_colons;
    let source = "pub fnc main(): int {\n  val x = connect host=\"π a=2\" port = 443 // c=2\n  return f ok=a == b :x\n}\n";
    let once = format_source_with_named_colons(source, false).unwrap();
    assert!(once.contains("val x = connect host: \"π a=2\" port: 443 // c=2"), "{once}");
    assert!(once.contains("return f ok: a == b :x"), "{once}");
    assert_eq!(once, format_source_with_named_colons(&once, false).unwrap());
}

#[test]
fn cli_colon_migration_is_optional_and_idempotent() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let run = |args: &[&str], source: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_oresfmt"))
            .args(args).arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(source.as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let source = "pub fnc main(): int {\n  return connect host=\"api.com\" :port\n}\n";
    assert!(run(&[], source).contains("host=\"api.com\" :port"));
    let once = run(&["--named-colons"], source);
    assert!(once.contains("host: \"api.com\" :port"));
    assert_eq!(once, run(&["--named-colons"], &once));
    assert!(run(&["--named-colons", "--check"], &once).is_empty());
}
