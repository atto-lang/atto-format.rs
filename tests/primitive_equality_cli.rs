//! The command line applies the rewrite to `.atto` and legacy `.ores` alike.
use std::fs;
use std::process::Command;

#[test]
fn both_extensions_are_rewritten_and_then_pass_check() {
    let dir = std::env::temp_dir().join(format!("oresfmt-primitive-eq-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    // The write guard refuses the `/var` symlink in the macOS temp path.
    let dir = fs::canonicalize(dir).unwrap();
    for extension in ["atto", "ores"] {
        let path = dir.join(format!("sample.{extension}"));
        fs::write(
            &path,
            "fnc zero(int n, User a, User b) -> bool {\n  return n == 0 && a == b;\n}\n",
        )
        .unwrap();
        let run = |mode: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_oresfmt"))
                .args(mode)
                .arg(&path)
                .output()
                .unwrap()
        };
        assert_eq!(run(&["--check"]).status.code(), Some(1), ".{extension}");
        let write = run(&["--write", "--ok-to-mod-outside-git"]);
        assert!(write.status.success(), "{write:?}");
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("return n eq 0 && a == b;"), "{written}");
        assert!(run(&["--check"]).status.success(), ".{extension}");
    }
    fs::remove_dir_all(&dir).unwrap();
}
