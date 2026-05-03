//! TLPI §63.9 — self-pipe trick: avoid signal/select race using a pipe.
//!
//! A `SIGINT` handler writes one byte to the write end of a non-blocking pipe.
//! The read end is added to the `select` fd set alongside any caller-supplied fds.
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

static mut PIPE_WRITE_FD: i32 = -1;

extern "C" fn sigint_handler(_sig: libc::c_int) {
    // SAFETY: PIPE_WRITE_FD is set once in main() before handler is installed.
    let wfd = unsafe { PIPE_WRITE_FD };
    if wfd >= 0 {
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

    // Make both pipe ends non-blocking.
    let flags = rustix::fs::fcntl_getfl(&pipe_r).context("F_GETFL read")?;
    rustix::fs::fcntl_setfl(&pipe_r, flags | OFlags::NONBLOCK).context("F_SETFL read")?;
    let flags = rustix::fs::fcntl_getfl(&pipe_w).context("F_GETFL write")?;
    rustix::fs::fcntl_setfl(&pipe_w, flags | OFlags::NONBLOCK).context("F_SETFL write")?;

    // SAFETY: PIPE_WRITE_FD is a process-wide global accessed only from signal handler.
    unsafe { PIPE_WRITE_FD = wfd };

    let sa = SigAction::new(
        SigHandler::Handler(sigint_handler),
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
                Err(nix::errno::Errno::EINTR) => {}

                Err(e) => return Err(e).context("select"),
            }
        }
    } else {
        let secs: i64 = args[1].parse().context("timeout")?;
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
        // Drain the pipe.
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
