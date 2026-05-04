//! TLPI §37.3 — daemon that re-reads its config on `SIGHUP` (`daemon_SIGHUP`, TLPI §37.3).
//!
//! By UNIX convention, `SIGHUP` ("hangup") was originally sent when a terminal
//! disconnected. For daemons — which have no controlling terminal — the convention
//! is to use SIGHUP as a "reload configuration" signal. This avoids stopping and
//! restarting the daemon just to pick up config changes. The pattern here uses an
//! atomic flag: the signal handler sets it (the only async-signal-safe operation
//! needed), and the main loop checks-and-clears the flag on each iteration, then
//! performs the actual reload work (which may call non-async-signal-safe functions
//! like `writeln!` and `flush()`). This avoids the danger of calling unsafe functions
//! directly from a signal handler.
//!
//! Usage: `daemon_SIGHUP [log-file]`
use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use tlpi_common::daemon;

// Flag set by the signal handler; read and cleared by the main loop.
// Relaxed ordering is sufficient: we only need atomic read-modify-write, not
// synchronisation of other memory accesses across the handler/main boundary.
static SIGHUP_RECEIVED: AtomicBool = AtomicBool::new(false);

extern "C" fn sighup_handler(_sig: libc::c_int) {
    // Only async-signal-safe operations here; an atomic store always qualifies.
    SIGHUP_RECEIVED.store(true, Ordering::Relaxed);
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let log_path = args.get(1).map_or("/tmp/daemon_sighup.log", String::as_str);

    // Daemonise before installing the signal handler so the handler is established
    // in the final daemon process, not in an intermediate fork that will exit.
    // SAFETY: called single-threaded before daemonising.
    unsafe { daemon::become_daemon(0) }.map_err(|e| anyhow::anyhow!("become_daemon: {e}"))?;

    let sa = SigAction::new(
        SigHandler::Handler(sighup_handler),
        // SA_RESTART lets system calls interrupted by SIGHUP restart automatically,
        // preventing spurious EINTR errors in the sleep below.
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sighup_handler is async-signal-safe (only atomic store).
    unsafe { sigaction(Signal::SIGHUP, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    let pid = rustix::process::getpid().as_raw_nonzero();
    // O_APPEND mode: each write atomically seeks to the end and appends; safe for
    // a daemon that opens the log once and writes to it over its lifetime.
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .with_context(|| format!("open log {log_path}"))?;
    writeln!(f, "Daemon started, PID={pid}").context("write start")?;

    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        // swap(false) atomically clears the flag and returns the old value,
        // preventing a missed SIGHUP between the check and the clear.
        if SIGHUP_RECEIVED.swap(false, Ordering::Relaxed) {
            // Non-async-signal-safe operations (I/O) are safe here because we are
            // back in the main loop, not inside the signal handler.
            writeln!(f, "SIGHUP received — reloading config").context("write reload")?;
            f.flush().context("flush")?;
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
