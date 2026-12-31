use oreslang_format::{FormatOptions, SuspensionWord, format_source, format_source_with};

fn assert_rewritten(source: &str) {
    let output = format_source(source).unwrap();
    assert!(!output.contains("async"), "{output}");
    assert!(output.contains("suspends"), "{output}");
    assert_eq!(format_source(&output).unwrap(), output, "not idempotent");
}

fn assert_kept(source: &str) {
    let output = format_source(source).unwrap();
    assert_eq!(
        output.matches("async").count(),
        source.matches("async").count(),
        "{output}"
    );
    assert!(!output.contains("suspends"), "{output}");
}

#[test]
fn every_async_function_is_rewritten() {
    for source in [
        "pub async fnc main(): int {\n  return 0;\n}\n",
        "async pub fnc main(List<string> args): void {\n  return;\n}\n",
        "pub async fnc load<T>(Box mut box): Result<Option<T>, Error> {\n  return Ok(None);\n}\n",
        "trap async fnc risky(): int {\n  return 1;\n}\n",
        "async // why\nfnc spread(): int {\n  return 1;\n}\n",
        "pub fnc async late(): int {\n  return 1;\n}\n",
        "async fnc gen(): int {\n  return 1;\n}\n",
    ] {
        assert_rewritten(source);
    }
}

#[test]
fn every_spelling_can_be_selected_and_existing_ones_are_kept() {
    let source = "susp fnc a(): int {\n  return 1;\n}\n\n\n∂ fnc b(): int {\n  return 1;\n}\n\n\n\
                  pub async fnc main(): int {\n  return 0;\n}\n";
    for (word, text) in [
        (SuspensionWord::Suspends, "suspends"),
        (SuspensionWord::Susp, "susp"),
        (SuspensionWord::Partial, "∂"),
    ] {
        let options = FormatOptions {
            suspension: word,
            ..FormatOptions::default()
        };
        let output = format_source_with(source, options).unwrap();
        assert!(
            output.contains(&format!("pub {text} fnc main()")),
            "{output}"
        );
        assert!(
            output.contains("susp fnc a()") && output.contains("∂ fnc b()"),
            "{output}"
        );
        assert_eq!(SuspensionWord::parse(text), Some(word));
    }
    assert_eq!(SuspensionWord::parse("async"), None);
}

#[test]
fn async_keeps_its_meaning_elsewhere() {
    for source in [
        "async routine pump(): void {\n  return;\n}\n",
        "async fnc generator* values(): AsyncIterator<int> {\n  yield 1;\n}\n",
        "async fnc gen* values(): AsyncIterator<int> {\n  yield 1;\n}\n",
        "gen* async fnc values(): AsyncIterator<int> {\n  yield 1;\n}\n",
        "async generator fnc values(): int {\n  yield 1;\n}\n",
        "async gen* values(): AsyncIterator<int> {\n  yield 1;\n}\n",
    ] {
        assert_kept(source);
    }
}

#[test]
fn conflicting_modifiers_stay_for_the_compiler_to_report() {
    for source in [
        "critical async fnc bad(): int {\n  return 1;\n}\n",
        "async suspends fnc bad(): int {\n  return 1;\n}\n",
        "suspends async fnc bad(): int {\n  return 1;\n}\n",
    ] {
        assert!(format_source(source).unwrap().contains("async"), "{source}");
    }
}

#[test]
fn comments_strings_and_names_are_not_modifiers() {
    let source = "// async fnc main(): int {\n/* async fnc main */\npub fnc main() -> string {\n  \
                  return \"async fnc main(): int {\";\n}\n";
    assert_eq!(format_source(source).unwrap(), source);
}
