//! TLPI §44.3 — Synchronise parent/children using pipe EOF as a barrier.
//!
//! A pipe's `read(2)` returns 0 (EOF) only when every file descriptor
//! referencing the write end has been closed. By giving each child a copy of
//! the write end, the parent can use a single blocking `read(2)` as a
//! "wait-for-all-children" barrier: once every child closes its write end,
//! the parent's read returns EOF. This is a lightweight alternative to looping
//! `waitpid(2)` calls and requires no signals or shared memory.
//!
//! Key syscalls: `pipe(2)`, `fork(2)`, `read(2)`, `close(2)`.
//!
//! Usage: `pipe_sync sleep-time...`
use std::fs::File;
use std::io::Read;
use std::time::SystemTime;

use anyhow::{Context, Result, bail};
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

fn curr_time() -> String {
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        bail!("Usage: {} sleep-time...", args[0]);
    }

    let sleep_times: Vec<u64> = args[1..]
        .iter()
        .map(|s| s.parse().expect("sleep-time"))
        .collect();

    let (read_fd, write_fd) = pipe().context("pipe")?;

    println!("{}  Parent started", curr_time());

    for (j, &secs) in sleep_times.iter().enumerate() {
        // SAFETY: single-threaded; no mutexes held across fork.
        match unsafe { fork() }.context("fork")? {
            ForkResult::Child => {
                // Each child inherits both ends of the pipe. The child only
                // needs the write end (implicitly — it just exits to close it).
                // `_exit` closes all fds, dropping the child's write-end copy.
                std::thread::sleep(std::time::Duration::from_secs(secs));
                println!(
                    "{}  Child {} (PID={}) closing pipe",
                    curr_time(),
                    j + 1,
                    std::process::id()
                );
                // SAFETY: _exit avoids running atexit handlers in the child.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
            ForkResult::Parent { .. } => {}
        }
    }

    // Parent drops its own write end so it is not counted as a live writer;
    // if the parent held the write end open, EOF would never arrive.
    drop(write_fd);
    let mut reader = File::from(read_fd);
    let mut dummy = [0u8; 1];
    // This `read(2)` blocks until all N children have exited (closing their
    // write-end copies), at which point the kernel delivers EOF (0 bytes).
    let n = reader.read(&mut dummy).context("read")?;
    if n != 0 {
        bail!("parent didn't get EOF");
    }
    println!("{}  Parent ready to go", curr_time());
    Ok(())
}
