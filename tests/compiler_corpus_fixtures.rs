//! Coverage for the compiler-corpus fixture directories under `tests/`
//! (`compiler_negative_cases/` and `compiler_parity_cases/`), which no other
//! test referenced.
//!
//! The negative cases are inputs the *compiler* rejects; the formatter's
//! contract with them is narrower: it either refuses the input with a
//! `FormatError` that names the problem, or accepts it and leaves it at a
//! fixed point. The parity cases are the shared scalar subset with the
//! independent LLVM fixtures: the formatter must accept them and its output
//! must be a stable fixed point (header spelling such as `:` vs `->` may
//! still normalize).
//!
//! Every file in both directories is classified below; an unclassified file
//! fails the suite so new corpus entries cannot land silently untested.

use std::fs;
use std::path::Path;

use oreslang_format::{format_source, is_formatted};

fn corpus(dir: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(dir);
    let mut cases: Vec<(String, String)> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{} must exist: {e}", root.display()))
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            let source = fs::read_to_string(&path).unwrap();
            (name, source)
        })
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "{} must not be empty", root.display());
    cases
}

fn assert_accepted_at_a_fixed_point(name: &str, source: &str) {
    let out =
        format_source(source).unwrap_or_else(|e| panic!("{name}: expected acceptance, got {e:?}"));
    assert!(
        is_formatted(&out).unwrap(),
        "{name}: formatter output must report formatted"
    );
    let again = format_source(&out).expect("idempotent reformat");
    assert_eq!(again, out, "{name}: reformatting must be a no-op");
}

#[test]
fn negative_cases_either_refuse_with_named_problem_or_stay_at_a_fixed_point() {
    for (name, source) in corpus("compiler_negative_cases") {
        match name.as_str() {
            // Retired `as` body separator: the formatter must refuse it and
            // point at the offending line (the same rejection the legacy
            // `.ores` round-trip copy relies on).
            "invalid_callable_as.ores" => {
                let err = format_source(&source).expect_err("retired `as` body must be rejected");
                assert_eq!(err.line(), 1, "error must name the first line");
                assert!(
                    err.message().contains("cannot use 'as'"),
                    "error must name the retired separator, got: {}",
                    err.message()
                );
            }
            // Unterminated brace block: refused with the unterminated-block
            // diagnostic anchored inside the file.
            "unclosed_callable.ores" => {
                let err =
                    format_source(&source).expect_err("unterminated `{` block must be rejected");
                assert!(
                    err.message().contains("unterminated"),
                    "error must name the unclosed block, got: {}",
                    err.message()
                );
                let line_count = source.lines().count();
                assert!(
                    (1..=line_count).contains(&err.line()),
                    "line {} must fall inside the {}-line file",
                    err.line(),
                    line_count
                );
            }
            // The compiler rejects assignment inside the `if` condition, but
            // the formatter is not the gatekeeper for that grammar: it must
            // accept the input and leave it untouched.
            "invalid_if_assignment.ores" => {
                assert_accepted_at_a_fixed_point(&name, &source);
            }
            other => panic!("unclassified negative case {other}"),
        }
    }
}

#[test]
fn parity_cases_reformat_to_a_stable_fixed_point() {
    for (name, source) in corpus("compiler_parity_cases") {
        match name.as_str() {
            "constant-main.ores" | "forward-call-main.ores" => {
                assert_accepted_at_a_fixed_point(&name, &source);
            }
            other => panic!("unclassified parity case {other}"),
        }
    }
}

#[test]
fn both_corpus_directories_are_fully_classified() {
    // Guards against a new fixture landing in either directory without a
    // matching match-arm above (the per-file tests panic, but this makes the
    // intent explicit and the failure message name the directory).
    let negatives: Vec<String> = corpus("compiler_negative_cases")
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let parity: Vec<String> = corpus("compiler_parity_cases")
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(
        negatives,
        vec![
            "invalid_callable_as.ores".to_string(),
            "invalid_if_assignment.ores".to_string(),
            "unclosed_callable.ores".to_string(),
        ]
    );
    assert_eq!(
        parity,
        vec![
            "constant-main.ores".to_string(),
            "forward-call-main.ores".to_string(),
        ]
    );
}
