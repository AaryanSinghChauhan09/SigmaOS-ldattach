# SigmaOS-ldattach

`ldattach` — attach a line discipline to a serial line. Faithful Rust
port of util-linux `ldattach(8)` 2.41.3 plus the Ubuntu
`-m/--mtu` GSM0710-framing patch shipped by the system oracle, verified
byte-identical against it — stdout, stderr, exit codes, and real pty
termios state.

## Usage

```sh
sigmaos-ldattach -d -s 9600 PPP /dev/ttyS0
sigmaos-ldattach -i IXON,-ICRNL -c 'AT' -p 2 GIGASET /dev/ttyUSB0
sigmaos-ldattach -m 512 GSM0710 /dev/ttyS1
```

`ldattach [options] <line discipline> <device>` sets the tty line
discipline via `TIOCSETD`, configures `struct termios` (speed, data
bits, parity, stop bits, iflag set/clear mask), sends an optional intro
command, then `daemon(0,0)` + `pause()` — or stays foreground with
`-d/--debug`.

## Line disciplines

`TTY SLIP MOUSE PPP STRIP AX25 X25 6PACK R3964 IRDA HDLC SYNC_PPP
SYNCPPP HCI GIGASET_M101 GIGASET PPS GSM0710` — case-insensitive, plus
numeric values. `GIGASET`/`GIGASET_M101` default to 115200 8n1.

## Options

| Option | Effect |
| --- | --- |
| `-i`, `--iflag <list>` | Set/clear `c_iflag` bits by name or octal (`IXON,-ICRNL`) |
| `-m`, `--mtu <n>` | GSM0710 framing MTU, 1–32768 (default 127) |
| `-s`, `-7`, `-8`, `-e`, `-o`, `-1`, `-2` | termios speed/parity/stop-bit controls |
| `-c <cmd>` | Intro command sent after attach |
| `-p <secs>` | Pause after the intro command |
| `-d`, `--debug` | Stay in foreground, no daemonize |
| `-V`, `-h` | Version / help |

## Fidelity notes

- glibc `cfsetspeed@GLIBC_2.42` baud-index semantics replicated
  bit-for-bit (never fails; `c_cflag` baud bits + `c_ispeed`/`c_ospeed`).
- Permuting `getopt_long` replica: abbreviations, ambiguity lists,
  `POSIXLY_CORRECT`, canonical-name error messages.

## Verification

- 160 CLI/edge + 26 pty end-to-end + 67 baud-rate cases — all
  byte-identical (stdout, stderr, rc, signal), including real
  `tcgetattr`/`TIOCSETD` behavior, GSM0710 `GSMIOC_*` ioctls, daemon
  mode, SIGINT handling, `/dev/full`, non-UTF8 argv, argv[0] variants.
- `cargo test`: 7 integration tests green; clippy `-D warnings` and
  `cargo fmt --check` clean.

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-ldattach)
- [Component registry page](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Component-SigmaOS-ldattach)
- License: GPL-3.0-or-later
