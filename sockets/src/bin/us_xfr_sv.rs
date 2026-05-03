//! Sockets — Unix-domain stream server (`us_xfr_sv`, TLPI §57.3).
//!
//! Listens on a Unix-domain `SOCK_STREAM` socket, accepts one client at a
//! time, and copies everything received to stdout.  Mirrors `us_xfr_sv.c`.
//!
//! Usage: `us_xfr_sv`
//!
//! Socket path: `/tmp/us_xfr` — remove before re-running or the bind will fail.
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use sockets::{SockType, read_line, unix_bind};

const SOCK_PATH: &str = "/tmp/us_xfr";
const BACKLOG: i32 = 5;

fn main() -> Result<()> {
    // Remove any stale socket file from a previous run.
    let _ = std::fs::remove_file(SOCK_PATH);

    let srv_fd = unix_bind(SOCK_PATH.as_ref(), SockType::STREAM).context("unix_bind")?;
    rustix::net::listen(&srv_fd, BACKLOG).context("listen")?;

    println!("Listening on {SOCK_PATH}");
    loop {
        let cl_fd = rustix::net::accept(&srv_fd).context("accept")?;
        println!("Accepted connection");

        loop {
            match read_line(cl_fd.as_fd()) {
                Ok(line) => print!("{line}"),
                Err(sockets::Error::ConnectionClosed) => break,
                Err(e) => return Err(e.into()),
            }
        }
        println!("[client disconnected]");
    }
}
