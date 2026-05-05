//! TLPI §28.2 — Read and display `acct_v3(5)` process-accounting records.
//!
//! Linux extended `acct_v3` records use full 32-bit UIDs/GIDs and include
//! PID and PPID fields absent from the older `struct acct`.  The elapsed
//! time is stored as a `float` (seconds), not a `comp_t`.  All other time
//! fields remain `comp_t` encoded.
//!
//! Usage: `acct_v3_view <acctfile>`
use std::io::Read;

use anyhow::{Context, Result, bail};

const ACCT_COMM: usize = 16;

/// Decoded on-disk layout of `struct acct_v3` (glibc `sys/acct.h`).
/// Size must be 64 bytes.
#[allow(clippy::struct_field_names)]
#[repr(C)]
struct AcctV3 {
    ac_flag: u8,
    ac_version: u8,
    ac_tty: u16,
    ac_exitcode: u32,
    ac_uid: u32,
    ac_gid: u32,
    ac_pid: u32,
    ac_ppid: u32,
    ac_btime: u32,
    ac_etime: f32,
    ac_utime: u16,
    ac_stime: u16,
    ac_mem: u16,
    ac_io: u16,
    ac_rw: u16,
    ac_minflt: u16,
    ac_majflt: u16,
    ac_swaps: u16,
    ac_comm: [u8; ACCT_COMM],
}

const _: () = assert!(std::mem::size_of::<AcctV3>() == 64);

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
        "{:<16} {:>6} {:>8} {:>8} {:>8} {:>8} {:>8}  BTime",
        "Command", "PID", "UID", "Flags", "UTime", "STime", "ETime(s)"
    );

    let rec_size = std::mem::size_of::<AcctV3>();
    let mut buf = vec![0u8; rec_size];

    loop {
        match file.read_exact(&mut buf) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e).context("read record"),
        }

        // SAFETY: buf has exactly rec_size bytes; AcctV3 is repr(C) with no padding.
        let rec: AcctV3 = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast()) };

        let name_end = rec
            .ac_comm
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(ACCT_COMM);
        let name = String::from_utf8_lossy(&rec.ac_comm[..name_end]);

        println!(
            "{:<16} {:>6} {:>8} {:>8} {:>8} {:>8} {:>8.3}  {}",
            name,
            rec.ac_pid,
            rec.ac_uid,
            flag_str(rec.ac_flag),
            decode_comp_t(rec.ac_utime),
            decode_comp_t(rec.ac_stime),
            rec.ac_etime,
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
    fn test_acct_v3_size() {
        assert_eq!(std::mem::size_of::<AcctV3>(), 64);
    }

    #[test]
    fn test_decode_comp_t_zero() {
        assert_eq!(decode_comp_t(0), 0);
    }

    #[test]
    fn test_decode_comp_t_exp_2() {
        // exp=2 → mantissa << 6 (×64)
        let c: u16 = (2 << 13) | 0x0a;
        assert_eq!(decode_comp_t(c), 10 * 64);
    }

    #[test]
    fn test_flag_str_core_xsig() {
        let s = flag_str(0x08 | 0x10);
        assert!(s.contains("CORE"));
        assert!(s.contains("XSIG"));
    }
}
