//! Sockets — Unix-domain stream client (`us_xfr_cl`, TLPI §57.3).
//!
//! Connects to the server socket at `/tmp/us_xfr` and sends all lines read
//! from stdin.  Mirrors `us_xfr_cl.c`.
//!
//! Usage: `us_xfr_cl`
use std::io::{BufRead as _, Write as _};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use sockets::{SockType, unix_connect, writen};

const SOCK_PATH: &str = "/tmp/us_xfr";

fn main() -> Result<()> {
    let fd = unix_connect(SOCK_PATH.as_ref(), SockType::STREAM).context("unix_connect")?;

    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let mut line = line.context("read stdin")?;
        line.push('\n');
        writen(fd.as_fd(), line.as_bytes()).context("writen")?;
    }
    std::io::stdout().flush().ok();
    Ok(())
}
