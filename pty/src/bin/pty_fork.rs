//! TLPI §64.5 — `ptyFork`: fork with child stdio connected to a pty slave.
//!
//! Demonstrates the `pty_fork` helper: after the fork, the child's stdin,
//! stdout, and stderr are all redirected to the slave end of a fresh pty pair.
//! The child is in a new session with the slave as its controlling terminal, so
//! job-control signals (e.g. `SIGINT`) sent from the keyboard reach the child
//! through the line discipline rather than the parent's process group.
//!
//! This binary runs `echo` in the child and the parent reads back the echoed
//! output through the master fd, demonstrating that the pty carries data in
//! both directions.
//!
//! Usage: `pty_fork`
use std::io::Write as _;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use nix::sys::wait::waitpid;
use pty::ForkChild;

fn run() -> Result<()> {
    match pty::pty_fork().context("pty_fork")? {
        ForkChild::Child => {
            // Child: stdio is the slave pty; write a greeting that the parent reads.
            println!("Hello from the child PTY");
            std::io::stdout().flush()?;
        }

        ForkChild::Parent {
            master_fd,
            child_pid,
            slave_name,
        } => {
            println!(
                "Parent: child pid={child_pid}, slave={slave_name}",
                slave_name = slave_name.to_string_lossy()
            );

            // Read the child's output from the master pty.
            let mut buf = [0u8; 256];
            loop {
                match rustix::io::read(&master_fd, &mut buf) {
                    // EIO means all slave fds closed (child exited); treat as EOF.
                    Ok(0) | Err(rustix::io::Errno::IO) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&buf[..n]);
                        print!(
                            "Parent read from master (fd {}): {text}",
                            master_fd.as_raw_fd()
                        );
                        std::io::stdout().flush()?;
                    }
                    Err(e) => return Err(e).context("read master"),
                }
            }

            waitpid(child_pid, None).context("waitpid")?;
            println!("Parent: child exited");
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
