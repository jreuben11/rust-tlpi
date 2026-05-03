//! Sockets — TCP echo client (`is_echo_cl`, TLPI §60.2).
//!
//! Connects to the echo server and sends lines from stdin, printing each
//! echoed response.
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
