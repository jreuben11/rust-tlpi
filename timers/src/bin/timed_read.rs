//! TLPI §23 — `select(2)` with timeout on stdin (`timed_read`).
//!
//! Waits up to `secs` seconds for input on stdin. Prints what was read or "Timed out".
//!
//! Usage: `timed_read <secs>`
use std::io::Read;

use anyhow::{Context, Result};
use nix::sys::select::{FdSet, select};
use nix::sys::time::TimeVal;

fn main() -> Result<()> {
    let secs: i64 = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("Usage: timed_read <secs>"))?
        .parse()
        .context("secs must be an integer")?;

    let mut rfds = FdSet::new();
    // SAFETY: stdin fd 0 is always valid in this process.
    rfds.insert(unsafe { std::os::unix::io::BorrowedFd::borrow_raw(0) });

    let mut tv = TimeVal::new(secs, 0);

    match select(1, Some(&mut rfds), None, None, Some(&mut tv)) {
        Ok(0) => {
            println!("Timed out after {secs}s");
        }
        Ok(_) => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .context("read stdin")?;
            println!("Read: {buf}");
        }
        Err(e) => {
            anyhow::bail!("select: {e}");
        }
    }

    Ok(())
}
