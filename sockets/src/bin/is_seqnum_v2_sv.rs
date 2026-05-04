//! Sockets — TCP sequence-number server v2 with explicit `SO_REUSEADDR` (`is_seqnum_v2_sv`, TLPI §59.12).
//!
//! Identical in behaviour to `is_seqnum_sv`, but explicitly demonstrates
//! `SO_REUSEADDR`.  Without this option, restarting a server that was recently
//! killed may fail with `EADDRINUSE` for up to 2×MSL (≈ 60 seconds) while the
//! previous connection lingers in TCP's `TIME_WAIT` state.
//!
//! `SO_REUSEADDR` tells the kernel to allow re-binding to a port still held by
//! a `TIME_WAIT` connection, enabling fast server restart during development.
//! Note: it does NOT allow two servers to bind to the same port simultaneously
//! (that requires `SO_REUSEPORT`).
//!
//! Key syscalls: `setsockopt(SO_REUSEADDR)`, `bind(2)`, `listen(2)`, `accept(2)`.
//!
//! Usage: `is_seqnum_v2_sv <port>`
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

    let (lfd, port) = inet_listen(&args[1], 5).context("inet_listen")?;
    println!("Listening on port {port}");

    loop {
        let cl_fd = rustix::net::accept(lfd.as_fd()).context("accept")?;
        let req = read_line(cl_fd.as_fd())
            .context("read")?
            .trim()
            .parse::<u64>()
            .unwrap_or(1);
        let seq = SEQ.fetch_add(req, Ordering::Relaxed);
        writen(cl_fd.as_fd(), format!("{seq}\n").as_bytes()).context("write")?;
    }
}
