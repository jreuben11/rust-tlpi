//! Sockets — Unix-domain stream server (`us_xfr_sv`, TLPI §57.3).
//!
//! Iterative Unix-domain `SOCK_STREAM` server: bind to a filesystem path,
//! listen for connections, accept one at a time, copy data to stdout.
//!
//! Unix-domain stream sockets are ideal for IPC within a host — they have lower
//! overhead than TCP (no IP header, no port lookup, no TCP state machine) and
//! preserve Unix permission semantics: the socket file's mode controls who can
//! connect.
//!
//! The stale file from a previous run must be removed before re-binding; the
//! server does this automatically with `remove_file` on startup.
//!
//! Key syscalls: `bind(2)`, `listen(2)`, `accept(2)`, `read(2)`.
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
