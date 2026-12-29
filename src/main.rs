// SPDX-License-Identifier: GPL-3.0-or-later
//! `ldattach` — attach a line discipline to a serial line.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/ldattach.c` including
//! the Ubuntu GSM0710 `-m/--mtu` patch.

#![forbid(unsafe_code)]

use sigmaos_ldattach as ld;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"ldattach")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"ldattach")
}

const VERSION: &str = "ldattach from util-linux 2.41.3\n";

/// `usage()` — USAGE_HEADER + option lines + generated tables.
fn usage() -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"\nUsage:\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" [options] <ldisc> <device>\n");
    b.extend_from_slice(b"\nAttach a line discipline to a serial line.\n");
    b.extend_from_slice(b"\nOptions:\n");
    b.extend_from_slice(b" -d, --debug             print verbose messages to stderr\n");
    b.extend_from_slice(b" -s, --speed <value>     set serial line speed\n");
    b.extend_from_slice(b" -c, --intro-command <string> intro sent before ldattach\n");
    b.extend_from_slice(b" -p, --pause <seconds>   pause between intro and ldattach\n");
    b.extend_from_slice(b" -7, --sevenbits         set character size to 7 bits\n");
    b.extend_from_slice(b" -8, --eightbits         set character size to 8 bits\n");
    b.extend_from_slice(b" -n, --noparity          set parity to none\n");
    b.extend_from_slice(b" -e, --evenparity        set parity to even\n");
    b.extend_from_slice(b" -o, --oddparity         set parity to odd\n");
    b.extend_from_slice(b" -1, --onestopbit        set stop bits to one\n");
    b.extend_from_slice(b" -2, --twostopbits       set stop bits to two\n");
    b.extend_from_slice(b" -i, --iflag [-]<iflag>  set input mode flag\n");
    b.extend_from_slice(b"\n -h, --help              display this help\n");
    b.extend_from_slice(b" -V, --version           display version\n");
    // Ubuntu patch: GSM0710 section.
    b.extend_from_slice(b"\nOptions relevant to GSM0710:\n");
    b.extend_from_slice(b" -m, --mtu <value>  set CMUX maximum frame size\n");
    b.extend_from_slice(b"\nKnown <ldisc> names:\n");
    b.extend_from_slice(&ld::print_table(ld::LD_DISCS));
    b.extend_from_slice(b"\n\nKnown <iflag> names:\n");
    b.extend_from_slice(&ld::print_table(ld::LD_IFLAGS));
    b.extend_from_slice(b"\nFor more details see ldattach(8).\n");
    ld::stdout_write_bytes(&b);
    ld::close_stdout_or_exit(0);
}

fn version() -> ! {
    ld::stdout_write(VERSION);
    ld::close_stdout_or_exit(0);
}

/// glibc getopt diagnostic + Try-line then exit 1 (`errtryhelp`).
fn gopt_err(msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    ld::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    ld::stderr_write_bytes(&t);
    exit(1);
}

/// Short-option "invalid option" diagnostic: argv[0] verbatim + Try.
fn gopt_invalid(c: u8) -> ! {
    let mut b = argv0_raw().to_vec();
    b.extend_from_slice(b": invalid option -- '");
    b.push(c);
    b.extend_from_slice(b"'\n");
    ld::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    ld::stderr_write_bytes(&t);
    exit(1);
}

/// Long option table in declaration order (patched): name, char, req.
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("speed", b's', true),
    ("sevenbits", b'7', false),
    ("eightbits", b'8', false),
    ("noparity", b'n', false),
    ("evenparity", b'e', false),
    ("oddparity", b'o', false),
    ("onestopbit", b'1', false),
    ("twostopbits", b'2', false),
    ("iflag", b'i', true),
    ("help", b'h', false),
    ("version", b'V', false),
    ("debug", b'd', false),
    ("intro-command", b'c', true),
    ("pause", b'p', true),
    ("mtu", b'm', true),
];

struct State {
    speed: i32,
    bits: u8,
    parity: u8,
    stop: u8,
    set_iflag: i32,
    clr_iflag: i32,
    intropause: i32,
    introparm: Option<Vec<u8>>,
    gsm_mtu: u32,
    /// non-option operands in order of appearance
    operands: Vec<Vec<u8>>,
}

/// getopt_long("dhV78neo12s:i:c:p:m:") emulation — permuting;
/// `POSIXLY_CORRECT` stops at the first non-option.
fn getopt(args: &[Vec<u8>], st: &mut State) {
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            st.operands.push(a.clone());
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                st.operands.extend_from_slice(&args[i..]);
                break;
            }
            st.operands.push(a.clone());
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(&m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 80);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(&m);
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let optarg: Option<Vec<u8>> = if let Some(v) = attached {
                if !req {
                    let mut m = Vec::with_capacity(chosen.len() + 40);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' doesn't allow an argument");
                    gopt_err(&m);
                }
                Some(v.to_vec())
            } else if req {
                i += 1;
                if i >= args.len() {
                    let mut m = Vec::with_capacity(chosen.len() + 30);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' requires an argument");
                    gopt_err(&m);
                }
                Some(args[i].clone())
            } else {
                None
            };
            apply(st, ch, optarg.as_deref());
            i += 1;
            continue;
        }
        // short cluster — getopt string "dhV78neo12s:i:c:p:m:"
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (ch, req) = match c {
                b's' | b'i' | b'c' | b'p' | b'm' => (c, true),
                b'd' | b'h' | b'V' | b'7' | b'8' | b'n' | b'e' | b'o' | b'1' | b'2' => (c, false),
                _ => gopt_invalid(c),
            };
            let optarg: Option<Vec<u8>> = if req {
                if j + 1 < b.len() {
                    // attached rest-of-cluster is the optarg
                    Some(b[j + 1..].to_vec())
                } else {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(40);
                        m.extend_from_slice(b"option requires an argument -- '");
                        m.push(c);
                        m.push(b'\'');
                        gopt_err(&m);
                    }
                    Some(args[i].clone())
                }
            } else {
                None
            };
            apply(st, ch, optarg.as_deref());
            if req {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
}

fn apply(st: &mut State, ch: u8, arg: Option<&[u8]>) {
    match ch {
        b'd' => ld::set_debug(true),
        b'1' => st.stop = b'1',
        b'2' => st.stop = b'2',
        b'7' => st.bits = b'7',
        b'8' => st.bits = b'8',
        b'n' => st.parity = b'n',
        b'e' => st.parity = b'e',
        b'o' => st.parity = b'o',
        b's' => st.speed = ld::strtos32_or_err(arg.unwrap_or(b""), b"invalid speed argument"),
        b'p' => {
            // uint32_t → int wraparound: values ≥ 2^31 become negative
            // and slip past the `> 10` check, exactly as in C.
            st.intropause =
                ld::strtou32_or_err(arg.unwrap_or(b""), b"invalid pause argument") as i32;
            if st.intropause > 10 {
                let mut m = b"invalid pause: ".to_vec();
                m.extend_from_slice(arg.unwrap_or(b""));
                ld::errx_b(1, &m);
            }
        }
        b'c' => st.introparm = arg.map(|a| a.to_vec()),
        b'i' => ld::parse_iflag(arg.unwrap_or(b""), &mut st.set_iflag, &mut st.clr_iflag),
        b'm' => {
            st.gsm_mtu =
                ld::str2num_or_err(arg.unwrap_or(b""), 10, b"invalid MTU argument", 1, 32768)
                    as u32;
        }
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    let raw0: Vec<u8> = env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"ldattach".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    ld::set_prog(prog());
    ld::init();
    ld::install_handlers();

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let mut st = State {
        speed: 0,
        bits: b'-',
        parity: b'-',
        stop: b'-',
        set_iflag: 0,
        clr_iflag: 0,
        intropause: 1,
        introparm: None,
        gsm_mtu: 127,
        operands: Vec::new(),
    };
    getopt(&args, &mut st);

    // argc - optind != 2 → "not enough arguments" (also fires for >2).
    if st.operands.len() != 2 {
        ld::warnx("not enough arguments");
        ld::tryhelp_exit(1);
    }

    // parse line discipline specification
    let mut ldisc = ld::lookup_table(ld::LD_DISCS, &st.operands[0]);
    if ldisc < 0 {
        ldisc = ld::strtos32_or_err(&st.operands[0], b"invalid line discipline argument");
    }

    // ldisc specific option settings
    if ldisc == 16 {
        // N_GIGASET_M101 device defaults.
        if st.speed == 0 {
            st.speed = 115200;
        }
        if st.bits == b'-' {
            st.bits = b'8';
        }
        if st.parity == b'-' {
            st.parity = b'n';
        }
        if st.stop == b'-' {
            st.stop = b'1';
        }
    }

    ld::attach(
        &st.operands[1],
        st.speed,
        st.bits,
        st.parity,
        st.stop,
        st.set_iflag,
        st.clr_iflag,
        st.introparm.as_deref(),
        st.intropause,
        ldisc,
        st.gsm_mtu,
        ld::debug_enabled(),
    );
}
