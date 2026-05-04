//! TLPI §37.2 — test harness for `become_daemon` (`test_become_daemon`, TLPI §37.2).
//!
//! This program is an integration test for the `become_daemon` binary. It demonstrates
//! the observable effect of daemonisation: the child process survives after the shell
//! (or test harness) returns from spawning it. The test spawns `become_daemon`, gives
//! it a moment to complete the double-fork and write its PID file, then reads the log
//! to confirm a PID was recorded. The daemon continues running independently; it is
//! not explicitly killed here because the OS will reclaim it when the test process exits
//! (the daemon's parent becomes init/systemd via the double-fork orphan adoption).
//!
//! Usage: `test_become_daemon`
use anyhow::{Context, Result};

fn run() -> Result<()> {
    // NamedTempFile creates a file with a unique path; holding the handle keeps the
    // path alive on disk until the handle is dropped (end of run()).
    let log = tempfile::NamedTempFile::new().context("tmpfile")?;
    let log_path = log.path().to_str().unwrap().to_owned();

    // spawn() returns immediately — the parent (this process) does NOT wait for
    // become_daemon to exit. That's intentional: daemons detach quickly via fork,
    // so the shell-level wait would return as soon as the first child exits (which
    // happens immediately in a double-fork daemonisation).
    std::process::Command::new(
        std::env::current_exe()
            .context("current_exe")?
            .parent()
            .unwrap()
            .join("become_daemon"),
    )
    .arg(&log_path)
    .spawn()
    .context("spawn become_daemon")?;

    // The daemon undergoes two forks plus setsid before writing the PID file;
    // 300 ms is generous enough for all that scheduling even on a loaded system.
    std::thread::sleep(std::time::Duration::from_millis(300));

    let contents = std::fs::read_to_string(&log_path).context("read log")?;
    println!("Log contents: {contents}");
    anyhow::ensure!(
        contents.contains("Daemon PID:"),
        "expected 'Daemon PID:' in log, got: {contents}"
    );
    println!("test_become_daemon: PASS");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
