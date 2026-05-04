//! TLPI §15.4 — `chmod(2)`: changing file permission bits.
//!
//! A file's permission bits (mode) are a 12-bit field in the inode:
//!   - Bits 9–11: SUID (4000), SGID (2000), sticky (1000)
//!   - Bits 6–8: owner read/write/execute
//!   - Bits 3–5: group read/write/execute
//!   - Bits 0–2: other read/write/execute
//!
//! `chmod(2)` requires the caller to be the file owner or have `CAP_FOWNER`.
//! The mode argument is **absolute**, not a delta — always specify all bits.
//!
//! `stat(2)` is called before and after to confirm the change; note that
//! `st_mode` includes the file-type bits (upper 4 bits) which we mask off
//! with `& 0o7777` to display just the permission/SUID bits.
//!
//! Key syscalls: `stat(2)`, `chmod(2)`.
//! Usage: `file_perms file octal-mode`
use anyhow::{Context, Result};
use rustix::fs::{Mode, chmod, stat};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file octal-mode", args[0]);
    let path = &args[1];
    // Mode is octal: e.g. "755" → owner rwx, group rx, other rx (plus no SUID/SGID).
    let mode_val = u32::from_str_radix(&args[2], 8)
        .with_context(|| format!("invalid octal mode {:?}", args[2]))?;
    let mode = Mode::from_bits_retain(mode_val);

    let before = stat(path).with_context(|| format!("stat({path})"))?;
    // `st_mode` upper bits encode the file type; mask to 12 permission bits only.
    println!("Before: {:04o}", before.st_mode & 0o7777);

    // `chmod` sets the mode to exactly the supplied bits; it does not merge with
    // the existing mode — all 12 bits are replaced atomically.
    chmod(path, mode).with_context(|| format!("chmod({path}, {mode_val:04o})"))?;

    let after = stat(path).with_context(|| format!("stat({path}) after chmod"))?;
    println!("After:  {:04o}", after.st_mode & 0o7777);

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
