# AGENTS.md — SigmaOS-ldattach

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `main.rs` (`#![forbid(unsafe_code)]`); libc FFI lives in `lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of util-linux `ldattach(8)` 2.41.3 + the Ubuntu
  `-m/--mtu` GSM0710 patch (the installed oracle is Ubuntu-patched).
- `cfsetspeed@GLIBC_2.42` semantics are replicated in Rust
  (`baud_index` + `c_cflag = (old & 0xeff0eff0) | idx | idx<<16`) —
  an unversioned Rust link resolves `GLIBC_2.2.5`, which fails where
  the oracle's 2.42 symbol never does.
- `-d`/`--debug` ordering quirk: `-i` before `-d` emits no iflag dbg
  line because `debug` is read live at parse time.
- Permuting `getopt_long("dhV78neo12s:i:c:p:m:")` replica: typed
  element in ambiguous/unrecognized messages, canonical names in
  requires-argument/doesn't-allow messages, `POSIXLY_CORRECT` support.
- `-p` intropause is C `int` — `4294967295` wraps to -1 and passes
  the `>10` check (`sleep` of a huge unsigned).
- Byte-oriented diagnostics: non-UTF8 argv prints raw bytes.

## Repository Skill

- Read `.agents/skills/sigmaos-ldattach-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
