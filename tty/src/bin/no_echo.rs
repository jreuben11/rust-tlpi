//! TLPI §62.2 — Disable terminal echo for password-style input (`no_echo`).
//!
//! Retrieves the current terminal settings with `tcgetattr(3)`, clears the
//! `ECHO` flag, applies the change with `TCSAFLUSH`, reads a line of input
//! without echoing it, then restores the original settings.  This is the
//! standard technique for reading passwords from a terminal.
//!
//! Usage: `no_echo`
use std::io::{BufRead, Write};

use anyhow::Result;
use rustix::fd::AsFd;
use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};

fn run() -> Result<()> {
    let stdin = rustix::stdio::stdin();

    let mut t = tcgetattr(stdin.as_fd()).map_err(|e| anyhow::anyhow!("tcgetattr: {e}"))?;
    let saved = t.clone();

    // Clear ECHO; all other flags (including ICANON) are left intact so
    // the user still gets line editing but no character echo.
    t.local_modes &= !LocalModes::ECHO;
    tcsetattr(stdin.as_fd(), OptionalActions::Flush, &t)
        .map_err(|e| anyhow::anyhow!("tcsetattr: {e}"))?;

    print!("Enter text: ");
    std::io::stdout().flush()?;

    let mut line = String::new();
    let result = std::io::stdin().lock().read_line(&mut line);

    // Restore original settings before reporting any error.
    tcsetattr(stdin.as_fd(), OptionalActions::Now, &saved)
        .map_err(|e| anyhow::anyhow!("tcsetattr restore: {e}"))?;

    match result {
        Ok(0) => println!("\nGot end-of-file/error on read"),
        Ok(_) => print!("\nRead: {line}"),
        Err(e) => anyhow::bail!("read: {e}"),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
