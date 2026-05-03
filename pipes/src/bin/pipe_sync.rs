//! TLPI §44.3 — synchronize parent/child using pipe EOF.
//!
//! Creates one child per sleep-time argument; each child sleeps the given
//! number of seconds then closes its copy of the pipe write end.  The parent
//! waits for EOF on the read end, which arrives only when all children have
//! closed their write ends.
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
                // Neither read_fd nor write_fd is referenced here;
                // _exit closes all OS fds including both pipe ends in the child.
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

    // Parent closes its write end so that only children's copies remain.
    drop(write_fd);
    let mut reader = File::from(read_fd);
    let mut dummy = [0u8; 1];
    let n = reader.read(&mut dummy).context("read")?;
    if n != 0 {
        bail!("parent didn't get EOF");
    }
    println!("{}  Parent ready to go", curr_time());
    Ok(())
}
