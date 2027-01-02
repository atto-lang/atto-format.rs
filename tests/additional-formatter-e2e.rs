//! Additional end-to-end formatter tests: idempotency, lexical masking,
//! error reporting and the `is_formatted` predicate. Formatter-only
//! contracts; no compiler or guest parity is claimed.
use oreslang_format::{FormatError, format_source, format_source_with_mtd, is_formatted};

#[test]
fn formatting_is_idempotent_and_preserves_strings_and_comments() {
    let source = "pub fnc main(): int {\n  val s = \"return 42; // not a comment\";\n  // return 99;\n  return 0;\n}\n";
    let once = format_source(source).expect("first format");
    let twice = format_source(&once).expect("second format");
    assert_eq!(once, twice, "formatter must be idempotent");
    assert!(is_formatted(&once).expect("is_formatted check"));
    assert!(once.contains("\"return 42; // not a comment\""), "{once}");
    assert!(once.contains("// return 99;"), "{once}");
}

#[test]
fn empty_and_whitespace_only_sources_format_to_empty() {
    let empty = format_source("").unwrap();
    assert!(
        empty.trim().is_empty(),
        "empty input must format to blank: {empty:?}"
    );
    assert_eq!(
        format_source(&empty).unwrap(),
        empty,
        "blank output must be idempotent"
    );
    let ws = format_source("   \n\n  ").unwrap();
    assert!(
        ws.trim().is_empty(),
        "whitespace-only input must format to blank: {ws:?}"
    );
    assert_eq!(
        format_source(&ws).unwrap(),
        ws,
        "blank output must be idempotent"
    );
    assert!(
        is_formatted(&empty).unwrap(),
        "formatter output must read as formatted"
    );
}

#[test]
fn mtd_variant_is_also_idempotent() {
    let source = "pub fnc main(): int {\nreturn 1;\n}\n";
    let once = format_source_with_mtd(source).expect("mtd format");
    assert_eq!(format_source_with_mtd(&once).unwrap(), once);
}

#[test]
fn format_error_carries_line_and_message() {
    // An unterminated string is a lexical error; the public error type
    // must expose a 1-based line and a human-readable message.
    let err: FormatError = format_source("pub fnc f(): int {\n  return \"unterminated;\n}\n")
        .expect_err("unterminated string must be rejected");
    assert!(err.line() >= 1, "line must be 1-based: {}", err.line());
    assert!(!err.message().is_empty());
    assert!(err.to_string().contains(&err.line().to_string()));
    assert!(std::error::Error::source(&err).is_none());
}

#[test]
fn is_formatted_rejects_unformatted_source() {
    let messy = "pub fnc main(): int {\nreturn 0;\n}\n";
    let formatted = format_source(messy).unwrap();
    assert_ne!(messy, formatted);
    assert!(!is_formatted(messy).unwrap());
    assert!(is_formatted(&formatted).unwrap());
}

#[test]
fn nested_blocks_round_trip_without_losing_markers() {
    let source = r#"pub fnc main(): int {
  if true {
    val x = 1;
    if x > 0 {
      return x;
    }
  }
  return 0;
}
"#;
    let once = format_source(source).unwrap();
    assert_eq!(format_source(&once).unwrap(), once);
    for marker in [
        "if true",
        "val x = 1;",
        "if x > 0",
        "return x;",
        "return 0;",
    ] {
        assert!(once.contains(marker), "lost {marker}: {once}");
    }
}
