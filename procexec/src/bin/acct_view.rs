//! TLPI §28.2 — Read and display `acct(5)` process-accounting records.
//!
//! When process accounting is enabled, the kernel writes one `struct acct`
//! record per terminated process.  The `comp_t` fields store CPU and memory
//! usage as a 16-bit "floating-point" value with a 3-bit base-8 exponent
//! and 13-bit mantissa.  `ac_uid`/`ac_gid` are truncated to 16 bits.
//!
//! Usage: `acct_view <acctfile>`
use std::io::Read;

use anyhow::{Context, Result, bail};

const ACCT_COMM: usize = 16;

/// Decoded on-disk layout of `struct acct` (v2, glibc `sys/acct.h`).
/// Size must be 64 bytes to match the kernel record.
#[repr(C)]
struct Acct {
    ac_flag: u8,
    _pad0: u8,
    ac_uid: u16,
    ac_gid: u16,
    ac_tty: u16,
    ac_btime: u32,
    ac_utime: u16,
    ac_stime: u16,
    ac_etime: u16,
    ac_mem: u16,
    ac_io: u16,
    ac_rw: u16,
    ac_minflt: u16,
    ac_majflt: u16,
    ac_swaps: u16,
    _pad1: u16,
    ac_exitcode: u32,
    ac_comm: [u8; ACCT_COMM + 1],
    _pad2: [u8; 10],
}

const _: () = assert!(std::mem::size_of::<Acct>() == 64);

/// Decode a `comp_t`: 3-bit base-8 exponent + 13-bit mantissa.
fn decode_comp_t(c: u16) -> u64 {
    let mantissa = u64::from(c & 0x1FFF);
    let exp = u32::from(c >> 13);
    mantissa << (exp * 3)
}

fn flag_str(flag: u8) -> String {
    let mut s = String::new();
    if flag & 0x01 != 0 {
        s.push_str("FORK ");
    }
    if flag & 0x02 != 0 {
        s.push_str("SU ");
    }
    if flag & 0x08 != 0 {
        s.push_str("CORE ");
    }
    if flag & 0x10 != 0 {
        s.push_str("XSIG ");
    }
    if flag & 0x20 != 0 {
        s.push_str("GROUP ");
    }
    if s.is_empty() {
        s.push('-');
    }
    s.trim_end().to_string()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <acctfile>", args[0]);
    }

    let mut file = std::fs::File::open(&args[1]).with_context(|| args[1].clone())?;

    println!(
        "{:<16} {:>5} {:>5} {:>6} {:>10} {:>10} {:>10}  BTime",
        "Command", "UID", "GID", "Flags", "UTime", "STime", "ETime"
    );

    let rec_size = std::mem::size_of::<Acct>();
    let mut buf = vec![0u8; rec_size];

    loop {
        match file.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e).context("read record"),
        }

        // SAFETY: buf has exactly rec_size bytes; Acct is repr(C) with no padding issues.
        let rec: Acct = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast()) };

        let name_end = rec
            .ac_comm
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(ACCT_COMM);
        let name = String::from_utf8_lossy(&rec.ac_comm[..name_end]);

        println!(
            "{:<16} {:>5} {:>5} {:>6} {:>10} {:>10} {:>10}  {}",
            name,
            rec.ac_uid,
            rec.ac_gid,
            flag_str(rec.ac_flag),
            decode_comp_t(rec.ac_utime),
            decode_comp_t(rec.ac_stime),
            decode_comp_t(rec.ac_etime),
            rec.ac_btime,
        );
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_comp_t_zero() {
        assert_eq!(decode_comp_t(0), 0);
    }

    #[test]
    fn test_decode_comp_t_no_exp() {
        // exp=0 → value = mantissa
        assert_eq!(decode_comp_t(42), 42);
    }

    #[test]
    fn test_decode_comp_t_exp_1() {
        // exp=1 → mantissa << 3 (×8)
        let c: u16 = (1 << 13) | 5; // exp=1, mantissa=5 → 5 << 3 = 40
        assert_eq!(decode_comp_t(c), 40);
    }

    #[test]
    fn test_decode_comp_t_exp_7() {
        // max exp=7 → mantissa << 21
        let c: u16 = (7 << 13) | 1; // exp=7, mantissa=1 → 1 << 21 = 2_097_152
        assert_eq!(decode_comp_t(c), 1u64 << 21);
    }

    #[test]
    fn test_flag_str_empty() {
        assert_eq!(flag_str(0), "-");
    }

    #[test]
    fn test_flag_str_fork_su() {
        let s = flag_str(0x01 | 0x02);
        assert!(s.contains("FORK"));
        assert!(s.contains("SU"));
    }

    #[test]
    fn test_acct_size() {
        assert_eq!(std::mem::size_of::<Acct>(), 64);
    }
}
