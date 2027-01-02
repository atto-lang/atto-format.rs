use oreslang_format::format_source;

fn golden(input: &str, expected: &str) {
    let output = format_source(input).unwrap();
    assert_eq!(output, expected);
    assert_eq!(format_source(&output).unwrap(), output);
}

#[test]
fn nested_using_scopes_add_one_space_but_other_blocks_add_two() {
    let expected = r#"pub susp fnc main() -> int {
  try {
    using await sqlite.open(path) as db {
     using await fs.tail(path) as log {
      using stdio.in.lines() as input {
       loop {
         if ready then
           consume(db, log, input);
         fi
         break;
       }
      }
     }
    }
    return 0;
  } catch (err) {
    return 1;
  }
}
"#;
    // Old four-space source with three nested resource scopes.
    let input = r#"pub susp fnc main() -> int {
    try {
        using await sqlite.open(path) as db {
            using await fs.tail(path) as log {
                using stdio.in.lines() as input {
                    loop {
                        if ready then
                            consume(db, log, input);
                        fi
                        break;
                    }
                }
            }
        }
        return 0;
    } catch (err) {
        return 1;
    }
}
"#;
    golden(input, expected);
    golden(&input.replace("    ", "\t"), expected);
}

#[test]
fn using_headers_can_span_lines_and_acquisition_braces_are_not_scope_braces() {
    let input = r#"fnc run() -> void {
using acquire(
obj{value: 1}
) as resource {
use_resource(resource);
}
using acquire() as other
{
if ready then
use_resource(other);
fi
}
return;
}
"#;
    let expected = r#"fnc run() -> void {
  using acquire(
    obj{value: 1}
  ) as resource {
   use_resource(resource);
  }
  using acquire() as other
  {
   if ready then
     use_resource(other);
   fi
  }
  return;
}
"#;
    golden(input, expected);
}

#[test]
fn strings_comments_and_contextual_member_names_do_not_open_using_scopes() {
    let expected = r#"fnc run() -> void {
  // using acquire() as fake {
  val text = "using acquire() as fake {";
  if ready then
    using_helper();
    resource.using();
  fi
  using acquire() as actual {
   // literal closing brace }
   use_resource(actual);
  }
  return;
}
"#;
    golden(expected, expected);
}

#[test]
fn closing_multiple_scopes_on_one_line_does_not_dedent_the_parent() {
    let source = "fnc run() -> void {\nusing a() as x {\nusing b() as y {\nuse_resource(x, y);\n}}\nreturn;\n}\n";
    let expected = "fnc run() -> void {\n  using a() as x {\n   using b() as y {\n    use_resource(x, y);\n  }}\n  return;\n}\n";
    golden(source, expected);
}

#[test]
fn malformed_scope_is_not_repaired() {
    assert!(format_source("fnc run() -> void {\nusing a() as x {\nreturn;\n}\n").is_err());
}

#[test]
fn original_stdio_select_demo_uses_one_space_resource_layout_through_cli() {
    // Snapshot from atto-poc/atto-stdio-cli-demo.atto src/select.atto,
    // blob 9088591be1748fbf2be4b021578b7e6a04faf997.
    let source = include_str!("fixtures/using-stdio-select-demo.atto");
    let formatted = format_source(source).unwrap();
    assert_eq!(format_source(&formatted).unwrap(), formatted);
    let using_lines: Vec<_> = formatted
        .lines()
        .filter(|line| line.trim_start().starts_with("using "))
        .collect();
    assert_eq!(using_lines.len(), 3);
    for (index, line) in using_lines.into_iter().enumerate() {
        assert_eq!(line.len() - line.trim_start().len(), 4 + index, "{line}");
    }
    for (prefix, spaces) in [("val recent =", 6), ("for line in", 6), ("loop {", 7)] {
        assert!(
            formatted
                .lines()
                .any(|line| line.starts_with(&format!("{}{prefix}", " ".repeat(spaces)))),
            "ordinary content must have exact indentation: {prefix}"
        );
    }
    assert!(formatted.lines().all(|line| !line.starts_with('\t')));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/using-stdio-select-demo.atto");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_oresfmt"))
        .arg("--stdout")
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), formatted);
}

#[test]
fn mixed_scope_depths_have_exact_weighted_indentation_and_restore_the_parent() {
    for depth in 1..=32 {
        let mut input = String::from("fnc run() -> void {\n");
        let mut expected = input.clone();
        for level in 0..depth {
            let header = format!("using acquire() as resource_{level} {{\n");
            input.push_str(&header);
            expected.push_str(&format!("{}{header}", " ".repeat(2 + level)));
        }
        input.push_str("if ready then\nwork();\nfi\n");
        expected.push_str(&format!(
            "{}if ready then\n{}work();\n{}fi\n",
            " ".repeat(2 + depth),
            " ".repeat(4 + depth),
            " ".repeat(2 + depth)
        ));
        for level in (0..depth).rev() {
            input.push_str("}\n");
            expected.push_str(&format!("{}}}\n", " ".repeat(2 + level)));
        }
        input.push_str("return;\n}\n");
        expected.push_str("  return;\n}\n");
        golden(&input, &expected);
    }
}

#[test]
fn explicit_named_stream_receive_arms_keep_operators_and_binding_tokens() {
    let input = "fnc run() -> void {\nusing acquire() as stream {\nselect {\nwhen stream >> val item -> {\nconsume(item);\n}\n}\n}\n}\n";
    let expected = "fnc run() -> void {\n  using acquire() as stream {\n   select {\n     when stream >> val item -> {\n       consume(item);\n     }\n   }\n  }\n}\n";
    golden(input, expected);
    for invalid in [
        "select { when stream > > val item -> {} }",
        "select { when stream >> val item - > {} }",
        "select { when stream >> val item => {} }",
        "select { when stream >> val -> {} }",
        "select { when stream >> val item -> consume(item); }",
    ] {
        assert!(format_source(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn exhaustive_mixed_scopes_restore_exact_columns_and_preserve_tokens() {
    // Each base-3 digit selects an ordinary brace, keyword, or using scope.
    // Test all 1,092 nonempty sequences up to depth six against an
    // independent weighted-stack oracle, including siblings after each pop.
    let mut cases = 0;
    for depth in 1..=6u32 {
        for mut pattern in 0..3usize.pow(depth) {
            let mut input = String::from("fnc run() -> void {\n");
            let mut expected = input.clone();
            let mut stack = Vec::new();
            let mut column = 2usize;
            for i in 0..depth {
                let kind = pattern % 3;
                pattern /= 3;
                let (header, close, weight) = match kind {
                    0 => ("loop {".to_string(), "}", 2),
                    1 => ("if ready then".to_string(), "fi", 2),
                    _ => (format!("using acquire({i}) as resource_{i} {{"), "}", 1),
                };
                input.push_str(&format!("\t{header}\n"));
                expected.push_str(&format!("{}{header}\n", " ".repeat(column)));
                stack.push((close, weight));
                column += weight;
            }
            let leaf = "consume(\"using fake as resource { }\");";
            input.push_str(&format!("{leaf}\n"));
            expected.push_str(&format!("{}{leaf}\n", " ".repeat(column)));
            while let Some((close, weight)) = stack.pop() {
                column -= weight;
                input.push_str(&format!("{close}\nwork();\n"));
                expected.push_str(&format!(
                    "{pad}{close}\n{pad}work();\n",
                    pad = " ".repeat(column)
                ));
            }
            input.push_str("return;\n}\n");
            expected.push_str("  return;\n}\n");
            golden(&input, &expected);
            cases += 1;
        }
    }
    assert_eq!(cases, 1092);
}
