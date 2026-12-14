//! Temporary rejection gate until every formatting pass supports opaque spans.
use oreslang_format::{format_source, format_source_with_mtd, is_formatted};

#[test]
fn pipe_templates_are_never_rewritten() {
    for source in [
        "fnc f() -> String {\nreturn @| a  b |;\n}\n",
        "fnc f() -> String {\nreturn @@333| A | B 333|;\n}\n",
        "fnc f() -> String {\nreturn @@<<EOF|\r\n  keep   this\r\n<<EOF|;\n}\n",
        "fnc f() -> String {\nreturn sql<schema=Foo>@@SQL|SELECT 1SQL|;\n}\n",
        "fnc f() -> String {\nreturn @@|x|;\n}\n",
        "fnc f() -> String {\nreturn \x60outer ${@@EOF|} EOF|}\x60;\n}\n",
    ] {
        let err = format_source(source).expect_err("must fail before any rewrite");
        assert!(err.message().contains("E_PIPE_TEMPLATE_FORMAT_UNSUPPORTED"));
        assert!(format_source_with_mtd(source).is_err());
        assert!(is_formatted(source).is_err());
    }
}

#[test]
fn markers_inside_existing_strings_or_comments_are_not_new_openers() {
    let source = "// @| @@EOF| comment\nfnc f() -> String {\nreturn \"@@SQL| @| literal\";\n}\n";
    let out = format_source(source).expect("old string and comment syntax");
    assert!(out.contains("\"@@SQL| @| literal\""));
    assert!(out.contains("// @| @@EOF| comment"));
}
