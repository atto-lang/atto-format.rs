use oreslang_format::format_source;

#[test]
fn preserves_typed_startup_and_explicit_inheritance() {
    let src = r#"define actor Parent as
config { int step; String label; }
receive(ActorMail<int> mail): void {
val c = spawn Child() with {
inherit { step; }
config { label = self.config.label; }
init { seed = mail.value; }
};
return;
}
end
"#;
    let formatted = format_source(src).unwrap();
    assert_eq!(format_source(&formatted).unwrap(), formatted);
    let compact = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(compact(&formatted), compact(src));
    for token in ["config {", "inherit {", "init {", "self.config.label"] {
        assert!(formatted.contains(token), "{formatted}");
    }
}
