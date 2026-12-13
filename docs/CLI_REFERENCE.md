# Formatter CLI reference

Current main Cargo binaries are `oresfmt` and `oreslang-format` (both include `src/cli_main.rs`, blob b218063033c971727f800670e9eeea220c87cb8d). Canonical `atto-format` binary is a candidate in [layout #124](https://github.com/atto-lang/atto-format.rs/pull/124); `atto format` registration is not present in inspected launcher main.

```text
oresfmt [--dry-run | --write | --check | --stdout | --analyze] [OPTIONS] PATH...
oresfmt [--check] -
```

| Option | Meaning |
|---|---|
| --dry-run | Preview, default; no writes |
| --write | Rewrite in place after Git safety checks |
| --check | Exit 1 for noncanonical input, no writes |
| --stdout | Print formatted single filesystem file |
| --analyze | Compiler static diagnostics; no execution or source writes; ORESLANG_BIN (default oreslang-core) selects compiler |
| --insert-mtd | Insert optional mtd on bare class/actor methods; incompatible with analyze |
| --ok-to-mod-dirty-files | Explicit write-only override for dirty tracked files |
| --ok-to-mod-untracked-files | Explicit write-only override for untracked/ignored files |
| --ok-to-mod-outside-git | Explicit write-only override outside Git worktree |
| -h, --help | Help |
| -V, --version | Version |

Modes mutually exclusive; safety overrides require write; write/analyze reject stdin; stdout requires one filesystem file. Review historical analyze status work [#54](https://github.com/atto-lang/atto-format.rs/pull/54), [#55](https://github.com/atto-lang/atto-format.rs/pull/55); do not infer compiler diagnostic parity from a formatter mode. This doc is independent of layout/code changes in #124.

Central recovery: [atto-cli-spec.md #6](https://github.com/atto-lang/atto-cli-spec.md/pull/6). Source inspection only; binaries and CI not executed in this pass. Do not infer release qualification or backend parity.
