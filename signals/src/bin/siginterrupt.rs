//! TLPI §21.5 — `SA_RESTART` vs interrupted system calls (`siginterrupt`).
//!
//! Installs a `SIGALRM` handler, arms a 1-second alarm, then calls `read(2)` on
//! a blocking pipe.  The write end is held open so `read` actually blocks.
//!
//! - Without `SA_RESTART`: `read` returns `EINTR` when the alarm fires.
//! - With    `SA_RESTART`: `read` is restarted; the write end is then closed so
//!   the restarted `read` sees EOF (0) immediately.
//!
//! Closing the write end BEFORE calling read would give EOF immediately, not EINTR.
//! The write end must remain open until SIGALRM fires so read actually blocks.
//!
//! Usage: `siginterrupt [sa_restart]`  (pass any arg to enable `SA_RESTART`)
use std::os::fd::AsRawFd;

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{alarm, pipe, read};

#[allow(clippy::missing_const_for_fn)] // extern "C" fn bodies cannot use const eval
extern "C" fn sigalrm_handler(_sig: i32) {
    // no-op: the signal only needs to interrupt the blocking read(2)
}

fn run() -> Result<()> {
    let use_restart = std::env::args().nth(1).is_some();

    let mut flags = SaFlags::empty();
    if use_restart {
        flags |= SaFlags::SA_RESTART;
    }
    let sa = SigAction::new(SigHandler::Handler(sigalrm_handler), flags, SigSet::empty());
    // SAFETY: handler is a no-op — always async-signal-safe.
    unsafe { sigaction(Signal::SIGALRM, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // Keep write end alive so read(2) actually blocks until SIGALRM fires.
    // Closing it before read would give EOF immediately with no signal delivery.
    let (read_fd, write_fd) = pipe().map_err(|e| anyhow::anyhow!("pipe: {e}"))?;

    println!("SA_RESTART={use_restart}; read blocking on pipe (alarm in 1s)...");
    alarm::set(1);

    let mut buf = [0u8; 16];
    match read(read_fd.as_raw_fd(), &mut buf) {
        Ok(0) => println!("read returned EOF (SA_RESTART={use_restart}: restarted, then saw EOF)"),
        Ok(n) => println!("read returned {n} bytes"),
        Err(nix::errno::Errno::EINTR) => {
            // Without SA_RESTART the alarm interrupted the blocking read.
            println!("read returned EINTR (no SA_RESTART; signal interrupted the syscall)");
        }
        Err(e) => return Err(anyhow::anyhow!("read: {e}")),
    }
    // Close the write end after read returns so the SA_RESTART case sees EOF on retry.
    drop(write_fd);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
