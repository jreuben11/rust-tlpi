//! `io_uring` supplement — `IORING_OP_ACCEPT` with `IORING_ACCEPT_MULTISHOT` (kernel ≥ 5.19).
//!
//! Creates a TCP listener, submits a single multishot-accept SQE, and handles two
//! client connections from a background thread before consuming the completions.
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

    // Submit one AcceptMulti SQE — it re-arms automatically after each accepted connection.
    let accept_e = opcode::AcceptMulti::new(types::Fd(listener.as_raw_fd()))
        .build()
        .user_data(0xac);

    // SAFETY: listener lives for the entire accept loop below.
    unsafe {
        ring.submission().push(&accept_e).context("sq push")?;
    }

    // Connect two clients from a background thread.
    let client_thread = thread::spawn(move || {
        for _ in 0..2 {
            TcpStream::connect(addr).expect("connect");
        }
    });

    // Drain two CQEs produced by the multishot accept.
    let mut accepted = 0usize;
    while accepted < 2 {
        ring.submit_and_wait(1).context("submit_and_wait")?;
        for cqe in ring.completion() {
            if cqe.result() < 0 {
                return Err(std::io::Error::from_raw_os_error(-cqe.result()).into());
            }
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
