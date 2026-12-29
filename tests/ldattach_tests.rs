//! Integration tests for SigmaOS-ldattach.

use sigmaos_ldattach::*;

// Line discipline numbers (linux/tty.h N_*).
const N_TTY: i32 = 0;
const N_SLIP: i32 = 1;
const N_PPP: i32 = 3;
const N_GIGASET_M101: i32 = 16;
const N_GSM0710: i32 = 21;

// iflag bit values (octal termbits).
const IF_IGNBRK: i32 = 0o1;
const IF_IGNPAR: i32 = 0o4;
const IF_ICRNL: i32 = 0o400;
const IF_IXON: i32 = 0o2000;
const IF_IXOFF: i32 = 0o10000;
const IF_IUTF8: i32 = 0o40000;

#[test]
fn lookup_table_is_case_insensitive() {
    assert_eq!(lookup_table(LD_DISCS, b"TTY"), N_TTY);
    assert_eq!(lookup_table(LD_DISCS, b"tty"), N_TTY);
    assert_eq!(lookup_table(LD_DISCS, b"PPP"), N_PPP);
    assert_eq!(lookup_table(LD_DISCS, b"gigaset"), N_GIGASET_M101);
    assert_eq!(lookup_table(LD_DISCS, b"gsm0710"), N_GSM0710);
    assert_eq!(lookup_table(LD_DISCS, b"slip"), N_SLIP);
    assert_eq!(lookup_table(LD_DISCS, b"nope"), -1);
    assert_eq!(lookup_table(LD_IFLAGS, b"ixon"), IF_IXON);
    assert_eq!(lookup_table(LD_IFLAGS, b"IGNPAR"), IF_IGNPAR);
    assert_eq!(lookup_table(LD_IFLAGS, b"iutf8"), IF_IUTF8);
    assert_eq!(lookup_table(LD_IFLAGS, b"nope"), -1);
}

#[test]
fn print_table_five_per_line() {
    let out = print_table(LD_IFLAGS);
    // 15 entries -> 3 lines of "  %-12s" rows.
    assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), 3);
    assert!(out.starts_with(b"  IGNBRK      "));
    assert!(out.windows(12).any(|w| w == b"  IUTF8     "));
    // LD_DISCS has 19 entries -> 3 full lines + 4 trailing entries.
    let out2 = print_table(LD_DISCS);
    assert_eq!(out2.iter().filter(|&&b| b == b'\n').count(), 3);
}

#[test]
fn parse_iflag_accumulates_set_and_clr() {
    let (mut set, mut clr) = (0i32, 0i32);
    parse_iflag(b"IXON,ICRNL", &mut set, &mut clr);
    assert_eq!(set, IF_IXON | IF_ICRNL);
    assert_eq!(clr, 0);

    parse_iflag(b"-IXOFF,-IGNBRK", &mut set, &mut clr);
    assert_eq!(clr, IF_IXOFF | IF_IGNBRK);
    // Accumulates across calls like the C globals.
    assert_eq!(set, IF_IXON | IF_ICRNL);

    // Numeric values and case-insensitivity.
    let (mut set2, mut clr2) = (0i32, 0i32);
    parse_iflag(b"ixon,-icrnl,4096", &mut set2, &mut clr2);
    assert_eq!(set2, IF_IXON | IF_IXOFF);
    assert_eq!(clr2, IF_ICRNL);

    // Empty tokens from consecutive/leading/trailing commas are skipped.
    let (mut set3, mut clr3) = (0i32, 0i32);
    parse_iflag(b",IXON,,ICRNL,", &mut set3, &mut clr3);
    assert_eq!(set3, IF_IXON | IF_ICRNL);
    assert_eq!(clr3, 0);
}

#[test]
fn my_cfsetspeed_gnu42_semantics() {
    // Bxxx index path: 9600 -> idx 0xd in both c_cflag halves.
    let mut t: libc::termios = unsafe { std::mem::zeroed() };
    t.c_cflag = 0xf00bf;
    assert_eq!(my_cfsetspeed(&mut t, 9600), 0);
    assert_eq!(t.c_ispeed, 9600);
    assert_eq!(t.c_ospeed, 9600);
    // (0xf00bf & 0xeff0eff0) | 0xd | (0xd<<16)
    assert_eq!(t.c_cflag, (0xf00bf & 0xeff0eff0) | 0xd | (0xd << 16));

    // Extended index path: 115200 -> 0x1002.
    let mut t2: libc::termios = unsafe { std::mem::zeroed() };
    t2.c_cflag = 0x8000f;
    assert_eq!(my_cfsetspeed(&mut t2, 115200), 0);
    let masked2 = 0x8000f & 0xeff0eff0;
    assert_eq!(t2.c_cflag, masked2 | 0x1002 | (0x1002 << 16));

    // Non-mapped speed -> BOTHER idx 0x1000.
    let mut t3: libc::termios = unsafe { std::mem::zeroed() };
    t3.c_cflag = 0xf;
    assert_eq!(my_cfsetspeed(&mut t3, 12345), 0);
    let masked3 = 0xf & 0xeff0eff0;
    assert_eq!(t3.c_cflag, masked3 | 0x1000 | (0x1000 << 16));
    assert_eq!(t3.c_ispeed, 12345);

    // Zero speed -> idx 0.
    let mut t4: libc::termios = unsafe { std::mem::zeroed() };
    t4.c_cflag = 0xffff;
    assert_eq!(my_cfsetspeed(&mut t4, 0), 0);
    assert_eq!(t4.c_ispeed, 0);
}

#[test]
fn gsm_config_layout_is_76_bytes() {
    // struct gsm_config must match linux/gsmmux.h for the ioctls.
    assert_eq!(std::mem::size_of::<GsmConfig>(), 76);
    assert_eq!(std::mem::align_of::<GsmConfig>(), 4);
}

#[test]
fn write_all_to_dev_null() {
    // /dev/null accepts everything; full buffer write succeeds.
    let fd = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY) };
    assert!(fd >= 0);
    assert_eq!(write_all(fd, b"intro command"), 0);
    unsafe { libc::close(fd) };
}

#[test]
fn strtos32_or_err_bounds() {
    // Valid boundary values return; invalid input would exit(1), so
    // only success paths are exercised in-process.
    assert_eq!(strtos32_or_err(b"2147483647", b"invalid iflag"), i32::MAX);
    assert_eq!(strtos32_or_err(b"-2147483648", b"invalid iflag"), i32::MIN);
    assert_eq!(strtos32_or_err(b"0", b"invalid iflag"), 0);
    assert_eq!(strtou32_or_err(b"4294967295", b"invalid mtu"), u32::MAX);
    assert_eq!(strtou32_or_err(b"0", b"invalid mtu"), 0);
}
