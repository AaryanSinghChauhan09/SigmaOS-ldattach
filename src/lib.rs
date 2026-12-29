// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-ldattach engine — faithful port of util-linux 2.41.3
//! `sys-utils/ldattach.c` (489 lines) including the Ubuntu
//! `ldattach-Allow-changing-the-MTU-for-GSM0710-framing` patch, plus
//! lib/strutils.c (`str2num_or_err`/`str2unum_or_err`/`ul_strtos64`/
//! `ul_strtou64`) and include/all-io.h (`write_all`) semantics.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::CStr;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();
static DEBUG: OnceLock<std::sync::atomic::AtomicI32> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"ldattach")
}

fn debug_flag() -> i32 {
    DEBUG
        .get_or_init(|| std::sync::atomic::AtomicI32::new(0))
        .load(std::sync::atomic::Ordering::Relaxed)
}

/// `debug = 1` (the C global, read live by `dbg`).
pub fn set_debug(v: bool) {
    DEBUG
        .get_or_init(|| std::sync::atomic::AtomicI32::new(0))
        .store(if v { 1 } else { 0 }, std::sync::atomic::Ordering::Relaxed);
}

/// Whether `-d/--debug` was seen (the C `debug` global).
pub fn debug_enabled() -> bool {
    debug_flag() != 0
}

/// `dbg`: `<prog>: <msg>` to stderr when debug is set, then flush all.
pub fn dbg(msg: &[u8]) {
    if debug_flag() == 0 {
        return;
    }
    // SAFETY: fflush(NULL) flushes all open streams.
    unsafe {
        libc::fflush(std::ptr::null_mut());
    }
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    // SAFETY: fflush(NULL) flushes all open streams.
    unsafe {
        libc::fflush(std::ptr::null_mut());
    }
}

/// `dbg("iflag (set/clear): %d/%d", ...)`.
pub fn dbg_iflag(set: i32, clr: i32) {
    let mut m = b"iflag (set/clear): ".to_vec();
    m.extend_from_slice(set.to_string().as_bytes());
    m.push(b'/');
    m.extend_from_slice(clr.to_string().as_bytes());
    dbg(&m);
}

/// `dbg("opened %s", dev)` — raw device bytes.
pub fn dbg_opened(dev: &[u8]) {
    let mut m = b"opened ".to_vec();
    m.extend_from_slice(dev);
    dbg(&m);
}

/// `dbg("set to raw %d %c%c%c: cflag=0x%x", ...)` — bits/parity/stop
/// are the raw option chars ('-' when unset).
pub fn dbg_raw(speed: i32, bits: u8, parity: u8, stop: u8, cflag: u32) {
    let mut m = b"set to raw ".to_vec();
    m.extend_from_slice(speed.to_string().as_bytes());
    m.push(b' ');
    m.push(bits);
    m.push(parity);
    m.push(stop);
    m.extend_from_slice(b": cflag=0x");
    m.extend_from_slice(format!("{cflag:x}").as_bytes());
    dbg(&m);
}

/// `dbg("intro command is '%s'", introparm)`.
pub fn dbg_intro(intro: &[u8]) {
    let mut m = b"intro command is '".to_vec();
    m.extend_from_slice(intro);
    m.push(b'\'');
    dbg(&m);
}

/// `dbg("waiting for %d seconds", intropause)` — signed %d.
pub fn dbg_waiting(secs: i32) {
    let mut m = b"waiting for ".to_vec();
    m.extend_from_slice(secs.to_string().as_bytes());
    m.extend_from_slice(b" seconds");
    dbg(&m);
}

/// `dbg("line discipline set to %d", ldisc)`.
pub fn dbg_ldisc(ldisc: i32) {
    let mut m = b"line discipline set to ".to_vec();
    m.extend_from_slice(ldisc.to_string().as_bytes());
    dbg(&m);
}

/// `handler`: `dbg("got SIG %i -> exiting", s)` then `_exit(0)`.
pub extern "C" fn sig_handler(s: libc::c_int) {
    let mut m = b"got SIG ".to_vec();
    m.extend_from_slice(s.to_string().as_bytes());
    m.extend_from_slice(b" -> exiting");
    dbg(&m);
    // SAFETY: _exit never returns.
    unsafe {
        libc::_exit(0);
    }
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    // C's flush_standard_stream zeroes errno first: a pre-set ferror
    // flag returns EOF with errno == 0 → bare "write error".
    unsafe {
        *libc::__errno_location() = 0;
        if libc::ferror(stdout) != 0 {
            return Err(0);
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut m = Vec::new();
            m.extend_from_slice(b"write error");
            err_errno_b(1, &m, e);
        }
        // C: _exit(CLOSE_EXIT_CODE) — write error always exits 1.
        std::process::exit(1);
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

// ---------------------------------------------------------------------------
// strutils.c number parsers — str2num_or_err / str2unum_or_err and the
// ul_strtos64 / ul_strtou64 cores they wrap.
// ---------------------------------------------------------------------------

fn cstr(s: &[u8]) -> std::ffi::CString {
    std::ffi::CString::new(s).unwrap_or_default()
}

/// Result of a strtoimax/strtoumax scan: value, consumed byte count,
/// errno as left by libc.
struct Scan {
    consumed: usize,
    errno: i32,
}

fn scan_i64(s: &[u8], base: i32) -> (i64, Scan) {
    let cs = cstr(s);
    // SAFETY: strtoimax parses a NUL-terminated buffer; endptr and errno
    // are read before `cs` is dropped.
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        // strtoimax ≡ strtoll on LP64 (glibc aliases them).
        let v = libc::strtoll(cs.as_ptr(), &mut end, base) as i64;
        let e = errno_now();
        let consumed = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, Scan { consumed, errno: e })
    }
}

fn scan_u64(s: &[u8], base: i32) -> (u64, Scan) {
    let cs = cstr(s);
    // SAFETY: strtoumax parses a NUL-terminated buffer.
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        // strtoumax ≡ strtoull on LP64.
        let v = libc::strtoull(cs.as_ptr(), &mut end, base) as u64;
        let e = errno_now();
        let consumed = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, Scan { consumed, errno: e })
    }
}

/// `ul_strtos64`: Ok(num) or Err(-errno).
fn ul_strtos64(s: &[u8], base: i32) -> Result<i64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    let (v, sc) = scan_i64(s, base);
    if sc.errno != 0 {
        return Err(-sc.errno);
    }
    if sc.consumed == 0 || sc.consumed < s.len() {
        // str == end || (end && *end)
        return Err(libc::EINVAL);
    }
    Ok(v)
}

/// `ul_strtou64`: Ok(num) or Err(-errno). Mirrors the C two-pass
/// strtoimax-then-strtoumax flow, including the `tmp < 0 → ERANGE`
/// shortcut that never calls strtoumax for negatives.
fn ul_strtou64(s: &[u8], base: i32) -> Result<u64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    // First pass: strtoimax into tmp (signed).
    let (tmp, sc1) = scan_i64(s, base);
    if tmp < 0 {
        return Err(-libc::ERANGE);
    }
    // errno was zeroed before strtoimax; C then zeroes it again before
    // strtoumax — a stale ERANGE from pass one is cleared.
    let (v, sc2) = scan_u64(s, base);
    if sc2.errno != 0 {
        return Err(-sc2.errno);
    }
    if sc2.consumed == 0 || sc2.consumed < s.len() {
        return Err(libc::EINVAL);
    }
    let _ = sc1;
    Ok(v)
}

/// `str2num_or_err(str, base, errmesg, low, up)` — exits on error.
/// Returns the parsed i64 (callers truncate to their target width).
pub fn str2num_or_err(s: &[u8], base: i32, errmesg: &[u8], low: i64, up: i64) -> i64 {
    let (num, rc) = match ul_strtos64(s, base) {
        Ok(v) => (v, 0),
        Err(e) => (0, e),
    };
    // C checks the global errno left by ul_strtos64 / the range check;
    // rc == -errno preserves that exactly.
    let erc = if rc == 0 && ((low != 0 && num < low) || (up != 0 && num > up)) {
        -libc::ERANGE
    } else {
        rc
    };
    if erc != 0 {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if erc == -libc::ERANGE {
            err_errno_b(1, &m, libc::ERANGE);
        }
        errx_b(1, &m);
    }
    num
}

/// `str2unum_or_err(str, base, errmesg, up)`.
pub fn str2unum_or_err(s: &[u8], base: i32, errmesg: &[u8], up: u64) -> u64 {
    let (num, rc) = match ul_strtou64(s, base) {
        Ok(v) => (v, 0),
        Err(e) => (0, e),
    };
    let erc = if rc == 0 && up != 0 && num > up {
        -libc::ERANGE
    } else {
        rc
    };
    if erc != 0 {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if erc == -libc::ERANGE {
            err_errno_b(1, &m, libc::ERANGE);
        }
        errx_b(1, &m);
    }
    num
}

/// `strtos32_or_err(s, errmesg)` = str2num_or_err base 10, i32 range.
pub fn strtos32_or_err(s: &[u8], errmesg: &[u8]) -> i32 {
    str2num_or_err(s, 10, errmesg, i32::MIN as i64, i32::MAX as i64) as i32
}

/// `strtou32_or_err(s, errmesg)` = str2unum_or_err base 10, u32 max.
pub fn strtou32_or_err(s: &[u8], errmesg: &[u8]) -> u32 {
    str2unum_or_err(s, 10, errmesg, u32::MAX as u64) as u32
}

// ---------------------------------------------------------------------------
// ldattach.c tables and helpers.
// ---------------------------------------------------------------------------

/// One `struct ld_table` row.
pub struct LdTable {
    /// Display / lookup name.
    pub name: &'static str,
    /// Numeric value (line discipline or iflag bit).
    pub value: i32,
}

// N_* line discipline numbers (linux/tty.h).
const N_TTY: i32 = 0;
const N_SLIP: i32 = 1;
const N_MOUSE: i32 = 2;
const N_PPP: i32 = 3;
const N_STRIP: i32 = 4;
const N_AX25: i32 = 5;
const N_X25: i32 = 6;
const N_6PACK: i32 = 7;
const N_R3964: i32 = 9;
const N_IRDA: i32 = 11;
const N_HDLC: i32 = 13;
const N_SYNC_PPP: i32 = 14;
const N_HCI: i32 = 15;
const N_GIGASET_M101: i32 = 16;
const N_PPS: i32 = 18;
const N_GSM0710: i32 = 21;

/// `ld_discs[]` — currently supported line disciplines plus aliases.
pub const LD_DISCS: &[LdTable] = &[
    LdTable {
        name: "TTY",
        value: N_TTY,
    },
    LdTable {
        name: "SLIP",
        value: N_SLIP,
    },
    LdTable {
        name: "MOUSE",
        value: N_MOUSE,
    },
    LdTable {
        name: "PPP",
        value: N_PPP,
    },
    LdTable {
        name: "STRIP",
        value: N_STRIP,
    },
    LdTable {
        name: "AX25",
        value: N_AX25,
    },
    LdTable {
        name: "X25",
        value: N_X25,
    },
    LdTable {
        name: "6PACK",
        value: N_6PACK,
    },
    LdTable {
        name: "R3964",
        value: N_R3964,
    },
    LdTable {
        name: "IRDA",
        value: N_IRDA,
    },
    LdTable {
        name: "HDLC",
        value: N_HDLC,
    },
    LdTable {
        name: "SYNC_PPP",
        value: N_SYNC_PPP,
    },
    LdTable {
        name: "SYNCPPP",
        value: N_SYNC_PPP,
    },
    LdTable {
        name: "HCI",
        value: N_HCI,
    },
    LdTable {
        name: "GIGASET_M101",
        value: N_GIGASET_M101,
    },
    LdTable {
        name: "M101",
        value: N_GIGASET_M101,
    },
    LdTable {
        name: "GIGASET",
        value: N_GIGASET_M101,
    },
    LdTable {
        name: "PPS",
        value: N_PPS,
    },
    LdTable {
        name: "GSM0710",
        value: N_GSM0710,
    },
];

/// iflag bit values (asm-generic/termbits.h, octal constants).
const IF_IGNBRK: i32 = 0o1;
const IF_BRKINT: i32 = 0o2;
const IF_IGNPAR: i32 = 0o4;
const IF_PARMRK: i32 = 0o10;
const IF_INPCK: i32 = 0o20;
const IF_ISTRIP: i32 = 0o40;
const IF_INLCR: i32 = 0o100;
const IF_IGNCR: i32 = 0o200;
const IF_ICRNL: i32 = 0o400;
const IF_IUCLC: i32 = 0o1000;
const IF_IXON: i32 = 0o2000;
const IF_IXANY: i32 = 0o4000;
const IF_IXOFF: i32 = 0o10000;
const IF_IMAXBEL: i32 = 0o20000;
const IF_IUTF8: i32 = 0o40000;

/// `ld_iflags[]` — known c_iflag names.
pub const LD_IFLAGS: &[LdTable] = &[
    LdTable {
        name: "IGNBRK",
        value: IF_IGNBRK,
    },
    LdTable {
        name: "BRKINT",
        value: IF_BRKINT,
    },
    LdTable {
        name: "IGNPAR",
        value: IF_IGNPAR,
    },
    LdTable {
        name: "PARMRK",
        value: IF_PARMRK,
    },
    LdTable {
        name: "INPCK",
        value: IF_INPCK,
    },
    LdTable {
        name: "ISTRIP",
        value: IF_ISTRIP,
    },
    LdTable {
        name: "INLCR",
        value: IF_INLCR,
    },
    LdTable {
        name: "IGNCR",
        value: IF_IGNCR,
    },
    LdTable {
        name: "ICRNL",
        value: IF_ICRNL,
    },
    LdTable {
        name: "IUCLC",
        value: IF_IUCLC,
    },
    LdTable {
        name: "IXON",
        value: IF_IXON,
    },
    LdTable {
        name: "IXANY",
        value: IF_IXANY,
    },
    LdTable {
        name: "IXOFF",
        value: IF_IXOFF,
    },
    LdTable {
        name: "IMAXBEL",
        value: IF_IMAXBEL,
    },
    LdTable {
        name: "IUTF8",
        value: IF_IUTF8,
    },
];

/// `lookup_table`: case-insensitive name lookup, -1 when absent.
pub fn lookup_table(tab: &[LdTable], s: &[u8]) -> i32 {
    for t in tab {
        if t.name.as_bytes().eq_ignore_ascii_case(s) {
            return t.value;
        }
    }
    -1
}

/// `print_table`: `  %-12s` per row, newline every 5 entries.
pub fn print_table(tab: &[LdTable]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, t) in tab.iter().enumerate() {
        out.extend_from_slice(b"  ");
        out.extend_from_slice(t.name.as_bytes());
        let pad = 12usize.saturating_sub(t.name.len());
        out.extend(std::iter::repeat(b' ').take(pad));
        if (i + 1) % 5 == 0 {
            out.push(b'\n');
        }
    }
    out
}

/// C `strtok(str, ",")` token stream over raw bytes: leading and
/// repeated delimiters are skipped; the string is not modified.
fn strtok_commas(s: &[u8]) -> Vec<&[u8]> {
    let mut v = Vec::new();
    let mut i = 0usize;
    while i < s.len() {
        while i < s.len() && s[i] == b',' {
            i += 1;
        }
        if i >= s.len() {
            break;
        }
        let start = i;
        while i < s.len() && s[i] != b',' {
            i += 1;
        }
        v.push(&s[start..i]);
    }
    v
}

/// `parse_iflag(optarg, &set, &clr)` — mutates the masks, may exit.
/// Returns nothing; `dbg` fires only when debug is already set (the
/// getopt-order quirk: `-i` before `-d` prints nothing).
pub fn parse_iflag(optarg: &[u8], set_iflag: &mut i32, clr_iflag: &mut i32) {
    // C strtok modifies `str` in place; tokens are slices here.
    let tokens = strtok_commas(optarg);
    for tok in tokens {
        // `if (*s == '-') s++;` — exactly one leading dash stripped.
        let mut s = tok;
        if !s.is_empty() && s[0] == b'-' {
            s = &s[1..];
        }
        let mut iflag = lookup_table(LD_IFLAGS, s);
        if iflag < 0 {
            iflag = strtos32_or_err(s, b"invalid iflag");
        }
        // `s > str && *(s - 1) == '-'` — true iff we stripped a dash.
        if s.len() != tok.len() && tok.first() == Some(&b'-') {
            *clr_iflag |= iflag;
        } else {
            *set_iflag |= iflag;
        }
    }
    dbg_iflag(*set_iflag, *clr_iflag);
}

// ---------------------------------------------------------------------------
// termios / tty engine.
// ---------------------------------------------------------------------------

const TIOCSETD: libc::c_ulong = 0x5423;
// GSMIOC_GETCONF/SETCONF — _IOR/_IOW('G', n, struct gsm_config) with
// sizeof(struct gsm_config) == 76.
const GSMIOC_GETCONF: libc::c_ulong = 0x804c4700;
const GSMIOC_SETCONF: libc::c_ulong = 0x404c4701;

/// `struct gsm_config` — 19 u32 fields per linux/gsmmux.h.
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct GsmConfig {
    /// adaption.
    pub adaption: u32,
    /// encapsulation.
    pub encapsulation: u32,
    /// initiator.
    pub initiator: u32,
    /// t1.
    pub t1: u32,
    /// t2.
    pub t2: u32,
    /// t3.
    pub t3: u32,
    /// n2.
    pub n2: u32,
    /// mru.
    pub mru: u32,
    /// mtu.
    pub mtu: u32,
    /// k.
    pub k: u32,
    /// i.
    pub i: u32,
    /// unused[8] padding.
    pub unused: [u32; 8],
}

/// `gsm0710_set_conf(tty_fd, mtu)` — ioctl returns are unchecked in C.
pub fn gsm0710_set_conf(tty_fd: i32, mtu: u32) {
    let mut c = GsmConfig::default();
    // SAFETY: tty_fd is a valid descriptor; gsm_config layout matches
    // linux/gsmmux.h. Return values are deliberately ignored, as in C.
    unsafe {
        libc::ioctl(tty_fd, GSMIOC_GETCONF, &mut c);
        c.initiator = 1;
        c.encapsulation = 0;
        c.mru = mtu;
        c.mtu = mtu;
        libc::ioctl(tty_fd, GSMIOC_SETCONF, &mut c);
    }
}

/// glibc ≥2.42 `cfsetspeed` speed→baud-index lookup. The installed
/// oracle links `cfsetspeed@GLIBC_2.42`, which never fails: it writes
/// ispeed/ospeed and folds the index into c_cflag twice. The older
/// `GLIBC_2.2.5` symbol (what an unversioned Rust link resolves to)
/// returns -1/EINVAL for these speeds, so the lookup is replicated
/// here bit-for-bit from the disassembly.
fn baud_index(speed: u32) -> u32 {
    match speed {
        50 => 0x1,
        75 => 0x2,
        110 => 0x3,
        134 => 0x4,
        150 => 0x5,
        200 => 0x6,
        300 => 0x7,
        600 => 0x8,
        1200 => 0x9,
        1800 => 0xa,
        2400 => 0xb,
        4800 => 0xc,
        9600 => 0xd,
        19200 => 0xe,
        38400 => 0xf,
        57600 => 0x1001,
        115200 => 0x1002,
        230400 => 0x1003,
        460800 => 0x1004,
        500000 => 0x1005,
        576000 => 0x1006,
        921600 => 0x1007,
        1000000 => 0x1008,
        1152000 => 0x1009,
        1500000 => 0x100a,
        2000000 => 0x100b,
        2500000 => 0x100c,
        3000000 => 0x100d,
        3500000 => 0x100e,
        4000000 => 0x100f,
        0 => 0,
        _ => 0x1000, // BOTHER
    }
}

/// `cfsetspeed@GLIBC_2.42` semantics: ispeed=ospeed=speed,
/// c_cflag = (c_cflag & 0xeff0eff0) | idx | (idx << 16); returns 0.
fn cfsetspeed_gnu42(ts: &mut libc::termios, speed: i32) -> i32 {
    let sp = speed as libc::speed_t;
    let idx = baud_index(sp);
    ts.c_ispeed = sp;
    ts.c_ospeed = sp;
    ts.c_cflag = (ts.c_cflag & 0xeff0eff0) | idx | (idx << 16);
    0
}

/// `my_cfsetspeed`: try cfsetspeed(); on failure use the BOTHER
/// (non-standard speed) path. With the 2.42 semantics cfsetspeed
/// never fails, so the fallback is dead code kept for fidelity.
pub fn my_cfsetspeed(ts: &mut libc::termios, speed: i32) -> i32 {
    if cfsetspeed_gnu42(ts, speed) == 0 {
        return 0;
    }
    dbg(b"using non-standard speeds");
    // BOTHER = 0010000 (octal) = 0x1000; CBAUD = 0x100f.
    const BOTHER: u32 = 0o10000;
    const CBAUD: u32 = 0x100f;
    ts.c_ispeed = speed as libc::speed_t;
    ts.c_ospeed = speed as libc::speed_t;
    ts.c_cflag &= !CBAUD;
    ts.c_cflag |= BOTHER;
    0
}

/// `write_all(fd, buf, count)` from include/all-io.h — loops on
/// partial writes, retries EINTR, sleeps 250 ms on EAGAIN.
/// Returns 0 on success, -1 on error.
pub fn write_all(fd: i32, buf: &[u8]) -> i32 {
    let mut count = buf.len();
    let mut off = 0usize;
    while count > 0 {
        // SAFETY: fd is a valid descriptor; buf slice is valid for
        // count bytes from off.
        let tmp = unsafe {
            *libc::__errno_location() = 0;
            libc::write(fd, buf[off..].as_ptr() as *const libc::c_void, count)
        };
        let e = errno_now();
        if tmp > 0 {
            let t = tmp as usize;
            count -= t;
            off += t;
        } else if e != libc::EINTR && e != libc::EAGAIN {
            return -1;
        }
        if e == libc::EAGAIN {
            // xusleep(250000)
            // SAFETY: plain nanosleep shim.
            unsafe {
                libc::usleep(250_000);
            }
        }
    }
    0
}

/// `signal(SIGKILL, handler); signal(SIGINT, handler);` at main() start.
pub fn install_handlers() {
    // SAFETY: sig_handler is a valid extern "C" fn; SIGKILL install
    // fails with EINVAL exactly as in C and is ignored.
    unsafe {
        libc::signal(
            libc::SIGKILL,
            sig_handler as *const () as libc::sighandler_t,
        );
        libc::signal(libc::SIGINT, sig_handler as *const () as libc::sighandler_t);
    }
}

/// The whole post-getopt device path: open → isatty → termios → intro
/// → TIOCSETD → gsm0710 → daemon → pause. Never returns on success.
/// `speed`/`bits`/`parity`/`stop` are the raw getopt chars ('-'=0 unset,
/// '1'/'2', '7'/'8', 'n'/'e'/'o').
#[allow(clippy::too_many_arguments)]
pub fn attach(
    dev: &[u8],
    speed: i32,
    bits: u8,
    parity: u8,
    stop: u8,
    set_iflag: i32,
    clr_iflag: i32,
    introparm: Option<&[u8]>,
    intropause: i32,
    ldisc: i32,
    gsm_mtu: u32,
    debug: bool,
) -> ! {
    set_debug(debug);
    let cs = cstr(dev);
    // SAFETY: open on a NUL-terminated path.
    let tty_fd = unsafe { libc::open(cs.as_ptr(), libc::O_RDWR | libc::O_NOCTTY) };
    if tty_fd < 0 {
        let e = errno_now();
        err_errno_b(1, &[b"cannot open ".as_slice(), dev].concat(), e);
    }
    // SAFETY: isatty on a valid fd.
    if unsafe { libc::isatty(tty_fd) } == 0 {
        let mut m = dev.to_vec();
        m.extend_from_slice(b" is not a serial line");
        errx_b(1, &m);
    }
    dbg_opened(dev);

    let mut ts: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: tcgetattr fills ts for a tty fd.
    if unsafe { libc::tcgetattr(tty_fd, &mut ts) } < 0 {
        let e = errno_now();
        let mut m = b"cannot get terminal attributes for ".to_vec();
        m.extend_from_slice(dev);
        err_errno_b(1, &m, e);
    }
    // SAFETY: cfmakeraw on a valid termios.
    unsafe { libc::cfmakeraw(&mut ts) };
    if speed != 0 && my_cfsetspeed(&mut ts, speed) < 0 {
        errx_b(
            1,
            &[
                b"speed ".as_slice(),
                speed.to_string().as_bytes(),
                b" unsupported".as_slice(),
            ]
            .concat(),
        );
    }

    const CSTOPB: u32 = 0o100;
    const CSIZE: u32 = 0o60;
    const CS7: u32 = 0o40;
    const CS8: u32 = 0o60;
    const PARENB: u32 = 0o400;
    const PARODD: u32 = 0o1000;
    const CREAD: u32 = 0o200;

    match stop {
        b'1' => ts.c_cflag &= !CSTOPB,
        b'2' => ts.c_cflag |= CSTOPB,
        _ => {}
    }
    match bits {
        b'7' => ts.c_cflag = (ts.c_cflag & !CSIZE) | CS7,
        b'8' => ts.c_cflag = (ts.c_cflag & !CSIZE) | CS8,
        _ => {}
    }
    match parity {
        b'n' => ts.c_cflag &= !(PARENB | PARODD),
        b'e' => {
            ts.c_cflag |= PARENB;
            ts.c_cflag &= !PARODD;
        }
        b'o' => ts.c_cflag |= PARENB | PARODD,
        _ => {}
    }

    ts.c_cflag |= CREAD;
    // C: `ts.c_iflag |= set_iflag; ts.c_iflag &= ~clr_iflag;` — the
    // masks are int; OR/AND-NOT on the promoted value then truncated
    // to tcflag_t, identical to wrapping u32 ops here.
    ts.c_iflag |= set_iflag as u32;
    ts.c_iflag &= !(clr_iflag as u32);

    // SAFETY: tcsetattr with TCSAFLUSH on a valid termios.
    if unsafe { libc::tcsetattr(tty_fd, libc::TCSAFLUSH, &ts) } < 0 {
        let e = errno_now();
        let mut m = b"cannot set terminal attributes for ".to_vec();
        m.extend_from_slice(dev);
        err_errno_b(1, &m, e);
    }

    dbg_raw(speed, bits, parity, stop, ts.c_cflag);

    if let Some(ip) = introparm {
        if !ip.is_empty() {
            dbg_intro(ip);
            if write_all(tty_fd, ip) != 0 {
                let e = errno_now();
                let mut m = b"cannot write intro command to ".to_vec();
                m.extend_from_slice(dev);
                err_errno_b(1, &m, e);
            }
            if intropause != 0 {
                dbg_waiting(intropause);
                // C: sleep(unsigned int) — the negative int wraps.
                // SAFETY: sleep(seconds) — return value ignored in C.
                unsafe {
                    libc::sleep(intropause as libc::c_uint);
                }
            }
        }
    }

    // Attach the line discipline.
    // SAFETY: TIOCSETD takes a pointer to int.
    let mut l = ldisc;
    if unsafe { libc::ioctl(tty_fd, TIOCSETD, &mut l) } < 0 {
        let e = errno_now();
        err_errno_b(1, b"cannot set line discipline", e);
    }
    dbg_ldisc(ldisc);

    // ldisc specific post-attach actions.
    if ldisc == N_GSM0710 {
        gsm0710_set_conf(tty_fd, gsm_mtu);
    }

    // Go into background if not in debug mode.
    if !debug {
        // SAFETY: daemon(0, 0) — nochdir=0, noclose=0.
        if unsafe { libc::daemon(0, 0) } < 0 {
            let e = errno_now();
            err_errno_b(1, b"cannot daemonize", e);
        }
    }

    // Sleep to keep the line discipline active.
    // SAFETY: pause() — interrupted only by the installed handler.
    unsafe {
        libc::pause();
    }
    std::process::exit(0);
}
