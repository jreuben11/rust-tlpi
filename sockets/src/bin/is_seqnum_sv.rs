//! Sockets — TCP sequence-number server (`is_seqnum_sv`, TLPI §60.1).
//!
//! An iterative TCP server that allocates globally-monotonic sequence numbers.
//! Each client sends a count N, and receives the value of a shared counter
//! before it is advanced by N — demonstrating a simple stateful TCP protocol.
//!
//! The `AtomicU64` counter uses `Ordering::Relaxed` because only one thread
//! accesses it (iterative server) and there is no ordering dependency with
//! other memory operations.  For a concurrent server `Ordering::SeqCst` or
//! a Mutex would be needed to prevent races.
//!
//! Key syscalls: `accept(2)`, `read(2)`, `write(2)`.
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
