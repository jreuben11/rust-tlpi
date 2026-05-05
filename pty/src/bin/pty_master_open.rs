//! TLPI §64.3 — Open a POSIX pseudoterminal master (`posix_openpt` sequence).
//!
//! Demonstrates the four-step POSIX pty setup: `posix_openpt(3)` opens the
//! master multiplexor device (`/dev/ptmx` on Linux), `grantpt(3)` adjusts the
//! slave's ownership (a no-op on Linux where the kernel handles it),
//! `unlockpt(3)` clears the slave-lock flag, and `ptsname(3)` returns the
//! slave device path (`/dev/pts/N`).  The master fd is kept open to prevent
//! the kernel from recycling the pty pair before the slave is opened.
//!
//! Usage: `pty_master_open`
use anyhow::Result;

fn run() -> Result<()> {
    let (master_fd, slave_name) = pty::pty_master_open()?;
    println!(
        "Opened pty master fd {}",
        std::os::fd::AsRawFd::as_raw_fd(&master_fd)
    );
    println!("Slave device: {}", slave_name.to_string_lossy());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
