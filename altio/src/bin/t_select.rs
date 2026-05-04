//! TLPI §63.1 — `select(2)` monitoring multiple file descriptors.
//!
//! `select(2)` is the original POSIX multiplexed I/O primitive. It takes three
//! bitmask `fd_sets` (read, write, except) and a timeout, then blocks until at least
//! one fd is ready or the timeout expires. On return the sets are modified in place
//! to indicate only the ready fds. Key limitations: `fd_sets` are limited to
//! `FD_SETSIZE=1024` bits, the entire set must be rebuilt each call, and performance
//! degrades linearly with the highest fd number. This program lets you experiment
//! interactively by passing fd numbers with 'r'/'w' suffixes on the command line.
//!
//! Usage: `t_select {timeout|-} fd-num[rw]...`
//!
//! `-` means infinite timeout; `r` = monitor read, `w` = monitor write.
//! Example: `t_select - 0rw 1w`
use std::os::fd::BorrowedFd;

use anyhow::{Context, Result, bail};
use nix::sys::select::{FdSet, select};
use nix::sys::time::{TimeVal, TimeValLike as _};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!(
            "Usage: {} {{timeout|-}} fd-num[rw]...\n  - means infinite timeout\n  r = monitor for read, w = monitor for write",
            args[0]
        );
    }

    // FdSet is a fixed 1024-bit bitmask; one bit per possible fd number.
    let mut readfds = FdSet::new();
    let mut writefds = FdSet::new();
    // nfds must be max(fd)+1; select only examines bits 0..nfds-1.
    let mut nfds = 0i32;

    for arg in &args[2..] {
        // Parse "FD[rw]" — split at the first 'r' or 'w' suffix character.
        let split = arg.find(['r', 'w']).unwrap_or(arg.len());
        let fd: i32 = arg[..split].parse().context("fd number")?;
        if fd >= 1024 {
            bail!("fd {fd} exceeds FD_SETSIZE (1024)");
        }
        if fd >= nfds {
            nfds = fd + 1;
        }
        // SAFETY: caller guarantees these are valid open fds.
        let bfd = unsafe { BorrowedFd::borrow_raw(fd) };
        let flags = &arg[split..];
        // Each insert sets the corresponding bit in the bitmask fd_set.
        if flags.contains('r') {
            readfds.insert(bfd);
        }
        if flags.contains('w') {
            writefds.insert(bfd);
        }
    }

    let ready = if args[1] == "-" {
        // NULL timeout: block indefinitely until at least one fd is ready.
        select(
            Some(nfds),
            Some(&mut readfds),
            Some(&mut writefds),
            None,
            None,
        )
        .context("select")?
    } else {
        let secs: i64 = args[1].parse().context("timeout")?;
        // Linux updates the timeout struct to reflect remaining time after select returns,
        // making it possible to report how long was left when a fd became ready early.
        let mut timeout = TimeVal::seconds(secs);
        let r = select(
            Some(nfds),
            Some(&mut readfds),
            Some(&mut writefds),
            None,
            Some(&mut timeout),
        )
        .context("select")?;
        println!(
            "timeout after select(): {}.{:03}",
            timeout.tv_sec(),
            timeout.tv_usec() / 1000
        );
        r
    };

    println!("ready = {ready}");
    for fd in 0..nfds {
        // After select, only the bits for ready fds remain set in each fd_set.
        // SAFETY: fd is within the range we registered.
        let bfd = unsafe { BorrowedFd::borrow_raw(fd) };
        println!(
            "{fd}: {}{}",
            if readfds.contains(bfd) { "r" } else { "" },
            if writefds.contains(bfd) { "w" } else { "" }
        );
    }
    Ok(())
}
