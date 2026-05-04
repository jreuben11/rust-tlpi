//! TLPI §63.9 — self-pipe trick: avoid signal/select race using a pipe.
//!
//! The fundamental problem: a signal arriving between the "check flag" and "call select"
//! steps in the main loop would be lost — select would block forever even though work
//! needs to be done. The self-pipe trick eliminates this race by turning signal delivery
//! into an fd event: the signal handler writes one byte to the write end of a pipe, and
//! the pipe's read end is included in the select fd set. Because the write happens in
//! the kernel's signal delivery path, it cannot be lost regardless of when it fires.
//! Both pipe ends are set `O_NONBLOCK` so the write never blocks (silently drops if full)
//! and the drain read never blocks after select returns.
//!
//! Usage: `self_pipe {timeout|-} fd...`
use std::os::fd::BorrowedFd;

use anyhow::{Context, Result, bail};
use nix::sys::select::{FdSet, select};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::time::{TimeVal, TimeValLike as _};
use rustix::fd::AsRawFd;
use rustix::fs::OFlags;
use rustix::pipe::pipe;

// Shared between main() and the signal handler. Written once before the handler is
// installed, then only read from the handler — no data race despite lack of atomics
// because C-ABI signal handlers run in the same thread as main().
static mut PIPE_WRITE_FD: i32 = -1;

extern "C" fn sigint_handler(_sig: libc::c_int) {
    // SAFETY: PIPE_WRITE_FD is set once in main() before handler is installed.
    let wfd = unsafe { PIPE_WRITE_FD };
    if wfd >= 0 {
        // Write one byte to the pipe; this makes the read end readable so select unblocks.
        // We ignore EAGAIN (pipe buffer full) because a full buffer means a byte is already
        // there — select will still wake the main loop.
        // SAFETY: valid fd; EAGAIN is expected and ignored (buffer full).
        let bfd = unsafe { BorrowedFd::borrow_raw(wfd) };
        let _ = rustix::io::write(bfd, b"x");
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!(
            "Usage: {} {{timeout|-}} fd...\n  '-' means infinite timeout",
            args[0]
        );
    }

    let (pipe_r, pipe_w) = pipe().context("pipe")?;
    let rfd = pipe_r.as_raw_fd();
    let wfd = pipe_w.as_raw_fd();

    // O_NONBLOCK on the write end prevents the signal handler from blocking if the
    // pipe's kernel buffer (default 64 KiB on Linux) is somehow full.
    // O_NONBLOCK on the read end lets us drain the pipe with a simple loop that exits
    // on EAGAIN rather than blocking.
    let flags = rustix::fs::fcntl_getfl(&pipe_r).context("F_GETFL read")?;
    rustix::fs::fcntl_setfl(&pipe_r, flags | OFlags::NONBLOCK).context("F_SETFL read")?;
    let flags = rustix::fs::fcntl_getfl(&pipe_w).context("F_GETFL write")?;
    rustix::fs::fcntl_setfl(&pipe_w, flags | OFlags::NONBLOCK).context("F_SETFL write")?;

    // Set the global before installing the handler to prevent a window where the
    // handler fires with an uninitialised fd number.
    // SAFETY: PIPE_WRITE_FD is a process-wide global accessed only from signal handler.
    unsafe { PIPE_WRITE_FD = wfd };

    let sa = SigAction::new(
        SigHandler::Handler(sigint_handler),
        // SA_RESTART: syscalls interrupted by SIGINT are automatically restarted,
        // except select(2) which returns EINTR; we handle EINTR in the loop below.
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigint_handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGINT, &sa) }.context("sigaction")?;

    // Build initial fd set from caller-supplied fds.
    let mut nfds = rfd + 1;
    let extra_fds: Vec<i32> = args[2..]
        .iter()
        .map(|s| s.parse::<i32>().context("fd"))
        .collect::<Result<_>>()?;

    for &fd in &extra_fds {
        // select's fd_set is a fixed 1024-bit array; fds ≥ FD_SETSIZE are undefined.
        if fd >= 1024 {
            bail!("fd {fd} exceeds FD_SETSIZE");
        }
        if fd + 1 > nfds {
            nfds = fd + 1;
        }
    }

    let mut readfds = FdSet::new();
    // SAFETY: rfd is a valid open pipe fd.
    readfds.insert(unsafe { BorrowedFd::borrow_raw(rfd) });
    for &fd in &extra_fds {
        // SAFETY: caller guarantees these fds are open.
        readfds.insert(unsafe { BorrowedFd::borrow_raw(fd) });
    }

    let ready = if args[1] == "-" {
        loop {
            match select(Some(nfds), Some(&mut readfds), None, None, None) {
                Ok(n) => break n,
                // EINTR: a signal interrupted select before any fd became ready.
                // Rebuild readfds (select modifies the set in place) and retry.
                Err(nix::errno::Errno::EINTR) => {}

                Err(e) => return Err(e).context("select"),
            }
        }
    } else {
        let secs: i64 = args[1].parse().context("timeout")?;
        // On Linux, select decrements the timeout struct to reflect elapsed time;
        // this lets us report how much time remained after the call.
        let mut timeout = TimeVal::seconds(secs);
        loop {
            match select(
                Some(nfds),
                Some(&mut readfds),
                None,
                None,
                Some(&mut timeout),
            ) {
                Ok(n) => {
                    println!(
                        "timeout after select(): {}.{:03}",
                        timeout.tv_sec(),
                        timeout.tv_usec() / 1000
                    );
                    break n;
                }
                Err(nix::errno::Errno::EINTR) => {}

                Err(e) => return Err(e).context("select"),
            }
        }
    };

    // SAFETY: rfd is still a valid open fd.
    if readfds.contains(unsafe { BorrowedFd::borrow_raw(rfd) }) {
        println!("A signal was caught");
        // Drain all bytes that signal handlers deposited so the pipe doesn't fill up
        // across repeated SIGINT deliveries.
        let mut ch = [0u8; 1];
        loop {
            match rustix::io::read(&pipe_r, &mut ch) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }

    println!("ready = {ready}");
    for &fd in &extra_fds {
        // SAFETY: same guarantee as above.
        let bfd = unsafe { BorrowedFd::borrow_raw(fd) };
        println!("{fd}: {}", if readfds.contains(bfd) { "r" } else { "" });
    }
    println!(
        "{rfd}: {}   (read end of pipe)",
        if readfds.contains(unsafe { BorrowedFd::borrow_raw(rfd) }) {
            "r"
        } else {
            ""
        }
    );
    Ok(())
}
