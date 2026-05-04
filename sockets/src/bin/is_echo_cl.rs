//! Sockets — TCP echo client (`is_echo_cl`, TLPI §60.2).
//!
//! Connects to the echo server and sends lines from stdin, printing each
//! echoed response.  Demonstrates the TCP stream read/write pattern:
//! - `writen` ensures all bytes are written even if the send buffer is full.
//! - `read_line` reads one line at a time, handling TCP's stream nature
//!   (a single `recv` may not return a complete line).
//!
//! TCP is a full-duplex, reliable, ordered byte stream.  The half-close on EOF
//! (`drop(fd)` at the end of stdin) lets the server detect client disconnect.
//!
//! Key syscalls: `connect(2)`, `write(2)`, `read(2)`.
//!
//! Usage: `is_echo_cl host port`
use std::io::{BufRead as _, Write as _};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use sockets::{inet_connect, read_line, writen};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 || args[1] == "--help" {
        bail!("Usage: {} host port", args[0]);
    }

    let fd = inet_connect(&args[1], &args[2], libc::SOCK_STREAM).context("inet_connect")?;

    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let mut line = line.context("read stdin")?;
        line.push('\n');
        writen(fd.as_fd(), line.as_bytes()).context("writen")?;
        let echo = read_line(fd.as_fd()).context("read_line")?;
        print!("{echo}");
        std::io::stdout().flush().ok();
    }
    Ok(())
}
