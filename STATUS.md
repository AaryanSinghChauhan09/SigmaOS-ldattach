# STATUS — SigmaOS-ldattach

- Port of util-linux 2.41.3 `sys-utils/ldattach.c` (489 lines) plus
  the Ubuntu patch `ldattach-Allow-changing-the-MTU-for-GSM0710-
  framing.patch` (`-m/--mtu`, range 1–32768) — the installed oracle is
  the Ubuntu-patched build.
- Oracle: system `ldattach` (util-linux 2.41.3-3ubuntu2.4).
- Differential verification: **160 CLI/edge + 26 pty end-to-end +
  67 baud-rate cases — all byte-identical** (stdout, stderr, rc,
  signal), including real pty `tcgetattr`/`TIOCSETD` behavior, GSM0710
  `GSMIOC_*` ioctls, intro-command bytes on the pty master, daemon
  mode, SIGINT `got SIG -> exiting`, `/dev/full`, non-UTF8 argv,
  argv[0] variants, `POSIXLY_CORRECT`.
- Key replica: glibc `cfsetspeed@GLIBC_2.42` (speed→baud-index lookup,
  `c_cflag = (old & 0xeff0eff0) | idx | idx<<16`, never fails) —
  disassembled from libc and matched on all 67 probed speeds.
- Tests: 7 integration tests green; `cargo clippy -- -D warnings`
  and `cargo fmt --check` clean.
- Known limits: baud-index map covers the 33 named speeds + BOTHER;
  any future glibc baud entries would need the same treatment.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `stable`
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
