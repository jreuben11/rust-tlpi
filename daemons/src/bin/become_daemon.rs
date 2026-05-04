//! TLPI §37.2 — daemonise the current process (`become_daemon`, TLPI §37.2).
//!
//! A daemon is a long-running background process detached from any controlling terminal.
//! The standard daemonisation sequence (implemented in `tlpi_common::daemon`) involves:
//! (1) `fork()` so the parent can exit — the shell thinks the command is done;
//! (2) `setsid()` to create a new session and lose the controlling terminal;
//! (3) `fork()` again so the daemon is not a session leader and cannot accidentally
//!     reacquire a controlling terminal by opening a terminal device;
//! (4) chdir("/") so the daemon doesn't prevent unmounting the filesystem it started in;
//! (5) redirect stdin/stdout/stderr to /dev/null so accidental stdio writes don't error.
//! After daemonising, this program writes its new PID to a log file and sleeps forever.
//!
//! Usage: `become_daemon [log-file]`
use std::io::Write as _;

use anyhow::{Context, Result};
use tlpi_common::daemon;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let log_path = args.get(1).map_or("/tmp/become_daemon.log", String::as_str);

    // become_daemon performs the double-fork + setsid sequence described above.
    // Must be called before any threads are spawned because fork() only duplicates
    // the calling thread; background threads are silently lost in the child.
    // SAFETY: called before any threads are spawned.
    unsafe { daemon::become_daemon(0) }.map_err(|e| anyhow::anyhow!("become_daemon: {e}"))?;

    // After become_daemon, getpid() returns the daemon's new PID (child of the second fork).
    // Writing this to a file lets supervisors and test harnesses find and kill the daemon.
    let pid = rustix::process::getpid().as_raw_nonzero();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(log_path)
        .with_context(|| format!("open log {log_path}"))?;
    writeln!(f, "Daemon PID: {pid}").context("write pid")?;

    // Real daemons would do work here (serve connections, process jobs, etc.).
    // This one just sleeps; it will be killed by SIGTERM from the test harness.
    loop {
        std::thread::sleep(std::time::Duration::from_hours(1));
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
