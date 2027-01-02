//! Public error-surface coverage for `FormatError` and the acceptance
//! envelope of the library API (`format_source`, `format_source_with_mtd`,
//! `is_formatted`).
//!
//! The existing suites assert *what* the formatter accepts or rejects; this
//! file pins the shape of the rejection contract itself: every error carries
//! a non-empty message, a 1-based line inside the offending source, and the
//! same value from both the plain and the `mtd` entry point.

use oreslang_format::{format_source, format_source_with_mtd, is_formatted};

fn err_line_count(source: &str) -> usize {
    source.lines().count()
}

fn both_entry_points_agree(source: &str) {
    let plain = format_source(source);
    let mtd = format_source_with_mtd(source);
    match (plain, mtd) {
        (Ok(a), Ok(b)) => assert_eq!(
            a, b,
            "mtd migration must not change output when nothing needs migrating"
        ),
        (Err(a), Err(b)) => {
            assert_eq!(a.line(), b.line(), "entry points must agree on error line");
            assert_eq!(
                a.message(),
                b.message(),
                "entry points must agree on error message"
            );
        }
        (p, m) => panic!("entry points disagree: plain={p:?} mtd={m:?}"),
    }
}

#[test]
fn empty_whitespace_and_comment_only_inputs_are_canonical_fixed_points() {
    // Inputs with no code normalize to a single newline; a lone newline and
    // a comment-only file are returned unchanged. All four must then be
    // fixed points of the formatter.
    for (source, expected) in [
        ("", "\n"),
        ("\n", "\n"),
        ("   \n\t\n", "\n"),
        ("// just a comment\n", "// just a comment\n"),
    ] {
        let out = format_source(source).unwrap_or_else(|e| panic!("{source:?} must format: {e:?}"));
        assert_eq!(out, expected, "{source:?} must normalize to {expected:?}");
        assert!(
            is_formatted(&out).unwrap(),
            "{source:?} must report formatted"
        );
        let again = format_source(&out).expect("reformat of output");
        assert_eq!(again, out, "{source:?} output must be a fixed point");
        both_entry_points_agree(source);
    }
}

#[test]
fn bare_cr_is_rejected_with_conversion_guidance_on_line_one() {
    let source = "let a = 1;\rlet b = 2;\n";
    let err = format_source(source).expect_err("bare CR must be rejected");
    assert_eq!(err.line(), 1);
    assert!(
        err.message().contains("bare CR"),
        "message must name the problem, got: {}",
        err.message()
    );
    assert!(
        err.message().contains("LF or CRLF"),
        "message must offer the fix, got: {}",
        err.message()
    );
    both_entry_points_agree(source);
}

#[test]
fn unterminated_blocks_report_a_line_inside_or_at_the_end_of_the_source() {
    let shallow = "fnc a() -> int {\n  return 1;\n";
    let err = format_source(shallow).expect_err("unterminated block");
    assert!(err.message().contains("unterminated"));
    // The diagnostic anchors at the offending block, which may be EOF
    // (one past the last line) when the file simply stops.
    assert!((1..=err_line_count(shallow) + 1).contains(&err.line()));

    let deep = "fnc a() -> int {\n  if true then {\n    return 1;\n  }\n";
    let err = format_source(deep).expect_err("nested unterminated block");
    assert!(err.message().contains("unterminated"));
    assert!((1..=err_line_count(deep) + 1).contains(&err.line()));
    both_entry_points_agree(shallow);
}

#[test]
fn multiline_string_literals_are_refused_rather_than_corrupted() {
    let source = "let s = \"abc\n";
    let err = format_source(source).expect_err("multiline literal must be refused");
    assert_eq!(err.line(), 1);
    assert!(
        err.message().contains("multiline string"),
        "message must name the refusal, got: {}",
        err.message()
    );
    both_entry_points_agree(source);
}

#[test]
fn compact_bang_keywords_are_rejected_with_the_stable_error_code() {
    let source = "pub fnc main(): int {\n  throw!oops;\n}\n";
    let err = format_source(source).expect_err("compact bang keyword");
    assert_eq!(err.line(), 2, "the error must anchor at the offending line");
    assert!(
        err.message().starts_with("E_BANG_KEYWORD_WHITESPACE:"),
        "message must carry the stable code prefix, got: {}",
        err.message()
    );
    both_entry_points_agree(source);
}

#[test]
fn format_error_is_clone_debug_and_partial_eq() {
    let a = format_source("let a = 1;\r").unwrap_err();
    let b = a.clone();
    assert_eq!(a, b, "cloned errors must compare equal");
    assert!(
        format!("{a:?}").contains(a.message()),
        "Debug output must surface the message"
    );
    assert!(!a.message().is_empty());
    assert!(a.line() >= 1);
    // The error must be usable as a boxed error value too.
    let boxed: Box<dyn std::error::Error + Send + Sync> = Box::new(a);
    assert!(!boxed.to_string().is_empty());
}
