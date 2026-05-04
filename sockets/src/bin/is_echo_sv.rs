//! Sockets — iterative TCP echo server (`is_echo_sv`, TLPI §60.2).
//!
//! Demonstrates the simplest TCP server structure: iterative (single-threaded),
//! handling one client at a time.  The server blocks in `accept(2)` waiting for
//! a new connection, then echoes data until the client closes the connection.
//!
//! Limitation: while serving one client, all other incoming connections queue
//! in the kernel's accept backlog (max 5 here) and wait.  For a production
//! server one would fork or spawn a thread per client — see `is_echo_v2_sv`.
//!
//! Key syscalls: `listen(2)`, `accept(2)`, `read(2)`, `write(2)`.
//!
//! Usage: `is_echo_sv <port>`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use sockets::{inet_listen, read_line, writen};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} port", args[0]);
    }
    let (srv_fd, port) = inet_listen(&args[1], 5).context("inet_listen")?;
    println!("Listening on port {port}");

    loop {
        let cl_fd = rustix::net::accept(&srv_fd).context("accept")?;
        loop {
            match read_line(cl_fd.as_fd()) {
                Ok(line) => writen(cl_fd.as_fd(), line.as_bytes()).context("writen")?,
                Err(sockets::Error::ConnectionClosed) => break,
                Err(e) => return Err(e.into()),
            }
        }
    }
}
