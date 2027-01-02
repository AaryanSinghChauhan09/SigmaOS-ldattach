# SigmaOS-ldattach

ldattach — attach a line discipline to a serial line (util-linux port)

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-ldattach`
- **Depends on:** none declared

## Overview

`ldattach` — attach a line discipline to a serial line. Faithful Rust
port of the util-linux `ldattach(8)` tool (2.41.3 + the Ubuntu
GSM0710 `-m/--mtu` patch shipped by the system oracle), verified
byte-identical against it (stdout, stderr, exit codes, real pty
termios state).

## Features

- `ldattach [options] <line discipline> <device>` — sets the tty line
  discipline via `TIOCSETD`, configures `struct termios` (speed, data
  bits, parity, stop bits, iflag set/clear mask), sends an optional
  intro command, then `daemon(0,0)` + `pause()` (or stays foreground
  with `-d/--debug`)
- Line disciplines: `TTY SLIP MOUSE PPP STRIP AX25 X25 6PACK R3964
  IRDA HDLC SYNC_PPP SYNCPPP HCI GIGASET_M101 GIGASET PPS GSM0710`
  (case-insensitive, plus numeric values); `GIGASET`/`GIGASET_M101`
  default to 115200 8n1
- `-i/--iflag <list>` — set/clear `c_iflag` bits by name or octal
  number (`IXON,-ICRNL`); `-m/--mtu` for GSM0710 framing (1–32768,
  default 127); `-s/-7/-8/-e/-o/-1/-2` termios controls; `-c` intro
  command; `-p` intro pause; `-d` debug; `-V/-h`
- glibc `cfsetspeed@GLIBC_2.42` baud-index semantics replicated
  bit-for-bit (never fails; `c_cflag` baud bits + `c_ispeed`/`c_ospeed`)
- Permuting `getopt_long` replica: abbreviations, ambiguity lists,
  `POSIXLY_CORRECT`, canonical-name error messages

## Usage

```sh
sigmaos-ldattach -d -s 9600 PPP /dev/ttyS0
sigmaos-ldattach -i IXON,-ICRNL -c 'AT' -p 2 GIGASET /dev/ttyUSB0
sigmaos-ldattach -m 512 GSM0710 /dev/ttyS1
```

## Verification

- 26 pty end-to-end cases + 67 baud-rate sweep + 160 CLI/edge cases —
  all byte-identical to the oracle (stdout, stderr, rc, signal),
  including real `tcgetattr` state on fresh ptys, `TIOCSETD` EPERM/EINVAL
  paths, daemon mode, SIGINT handling, `/dev/full`, non-UTF8 argv,
  argv[0] variants, `POSIXLY_CORRECT`
- `cargo test`: 7 integration tests green
- `cargo clippy -- -D warnings` and `cargo fmt --check` clean

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-ldattach)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
