//! `io_uring` supplement — `IORING_OP_ACCEPT` with `IORING_ACCEPT_MULTISHOT` (kernel ≥ 5.19).
//!
//! A normal `IORING_OP_ACCEPT` SQE is consumed after the first connection and must be
//! resubmitted. `AcceptMulti` uses `IORING_ACCEPT_MULTISHOT`: the single SQE stays
//! armed in the kernel and generates one CQE per accepted connection automatically.
//! The CQE result holds the new connection fd (as `accept4(2)` would return).
//! Each CQE produced by a multishot op has `IORING_CQE_F_MORE` set in its flags
//! until the op is cancelled, indicating the SQE remains active.
//!
//! This pattern is ideal for high-connection-rate servers: one submission, unlimited
//! completions, no per-connection re-arm cost.
//!
//! Usage: `multishot_accept`
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::thread;

use anyhow::{Context, Result};
use io_uring::{IoUring, opcode, types};

fn main() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").context("bind")?;
    let addr = listener.local_addr().context("local_addr")?;
    println!("Listening on {addr}");

    let mut ring = IoUring::new(16).context("io_uring_setup")?;

    // A single AcceptMulti SQE replaces the traditional accept loop that re-submits after
    // each connection. The kernel keeps this op alive and posts a new CQE per connection.
    let accept_e = opcode::AcceptMulti::new(types::Fd(listener.as_raw_fd()))
        .build()
        .user_data(0xac);

    // SAFETY: listener lives for the entire accept loop below.
    unsafe {
        ring.submission().push(&accept_e).context("sq push")?;
    }

    // Clients connect from a background thread so the main thread can block in the CQE loop.
    let client_thread = thread::spawn(move || {
        for _ in 0..2 {
            TcpStream::connect(addr).expect("connect");
        }
    });

    // Each iteration of submit_and_wait(1) blocks until at least one new CQE appears.
    // Because the multishot SQE stays armed, no re-submit is needed between connections.
    let mut accepted = 0usize;
    while accepted < 2 {
        ring.submit_and_wait(1).context("submit_and_wait")?;
        for cqe in ring.completion() {
            if cqe.result() < 0 {
                return Err(std::io::Error::from_raw_os_error(-cqe.result()).into());
            }
            // The CQE result for IORING_OP_ACCEPT is the new connected fd, as from accept4(2).
            let conn_fd = cqe.result();
            println!("Accepted connection on fd {conn_fd} (CQE #{accepted})");
            // SAFETY: conn_fd is a valid fd returned by the kernel accept.
            unsafe { libc::close(conn_fd) };
            accepted += 1;
        }
    }

    client_thread.join().expect("client thread");
    println!("Accepted {accepted} connections via IORING_ACCEPT_MULTISHOT");
    Ok(())
}
