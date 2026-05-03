//! Sockets — TCP sequence-number server (`is_seqnum_sv`, TLPI §60.1).
//!
//! Each client sends a requested count; the server responds with the next
//! sequence number and advances by that count.  Mirrors `is_seqnum_sv.c`.
//!
//! Usage: `is_seqnum_sv <port>`
use std::os::fd::AsFd as _;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};
use sockets::{inet_listen, read_line, writen};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} port", args[0]);
    }
    let (srv_fd, port) = inet_listen(&args[1], 5).context("inet_listen")?;
    println!("Listening on port {port}");

    loop {
        let cl_fd = rustix::net::accept(&srv_fd).context("accept")?;

        let line = match read_line(cl_fd.as_fd()) {
            Ok(l) => l,
            Err(sockets::Error::ConnectionClosed) => continue,
            Err(e) => return Err(e.into()),
        };

        let count: u64 = line.trim().parse().unwrap_or(1);
        let seq = SEQ.fetch_add(count, Ordering::Relaxed);
        let reply = format!("{seq}\n");
        writen(cl_fd.as_fd(), reply.as_bytes()).context("writen")?;
    }
}
