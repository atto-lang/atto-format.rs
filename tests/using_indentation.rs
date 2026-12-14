use oreslang_format::format_source;

fn golden(input: &str, expected: &str) {
    let output = format_source(input).unwrap();
    assert_eq!(output, expected);
    assert_eq!(format_source(&output).unwrap(), output);
}

#[test]
fn nested_using_scopes_are_flat_but_other_blocks_keep_two_spaces() {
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
fn strings_comments_and_contextual_member_names_do_not_open_flat_scopes() {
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
    let expected = "fnc run() -> void {\n  using a() as x {\n  using b() as y {\n  use_resource(x, y);\n  }}\n  return;\n}\n";
    golden(source, expected);
}

#[test]
fn malformed_scope_is_not_repaired() {
    assert!(format_source("fnc run() -> void {\nusing a() as x {\nreturn;\n}\n").is_err());
}
