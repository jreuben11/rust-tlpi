//! TLPI §23 — `select(2)` with timeout on stdin (`timed_read`).
//!
//! Demonstrates using `select(2)` to implement a non-blocking read with timeout.
//! `select(2)` monitors a set of file descriptors and returns when any become
//! ready for the specified operation (read/write/exceptional), or when a timeout expires.
//!
//! This is the canonical pattern for "read with timeout" in Unix programs — used
//! in shells (`read -t`), network servers with idle-client detection, and any
//! interactive program that needs to handle both input and timer events.
//!
//! Note: `select(2)` is limited to fd numbers < `FD_SETSIZE` (1024 on Linux).
//! For higher fd numbers or better performance use `poll(2)` or `epoll(7)`.
//!
//! Key syscall: `select(2)`. Crate: `nix::sys::select`.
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

    // select(2) modifies tv in place to reflect remaining time; we pass secs seconds.
    let mut tv = TimeVal::new(secs, 0);

    // nfds = 1 (= highest fd number + 1): the kernel only checks fds 0..nfds-1.
    match select(1, Some(&mut rfds), None, None, Some(&mut tv)) {
        // select returning 0 means the timeout elapsed with no fd becoming ready.
        Ok(0) => {
            println!("Timed out after {secs}s");
        }
        // One or more fds are ready; fd 0 (stdin) has data — read it.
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
