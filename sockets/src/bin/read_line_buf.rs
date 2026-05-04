//! Sockets — buffered line reader demo (`read_line_buf`, TLPI §61.x).
//!
//! Demonstrates that sockets are file descriptors and can be wrapped in
//! `std::io::BufReader` for efficient line-at-a-time reading.  Without
//! buffering, reading a line one byte at a time would require 1 `read(2)`
//! syscall per character — very inefficient.  `BufReader` amortises this by
//! reading chunks and buffering internally.
//!
//! `socketpair(2)` creates two connected anonymous sockets — often used for
//! parent-child IPC after `fork(2)` (each side closes one end).  Here we use
//! it without forking to demonstrate the buffered-read concept in-process.
//!
//! Key syscalls: `socketpair(2)`, `write(2)`, `read(2)`.
//!
//! Usage: `read_line_buf`
use std::io::BufRead as _;
use std::os::fd::{AsFd as _, FromRawFd as _, IntoRawFd as _};

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let (r_fd, w_fd) = rustix::net::socketpair(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )
    .context("socketpair")?;

    let lines = ["hello buffered world\n", "second line\n", "third\n"];
    for line in lines {
        sockets::writen(w_fd.as_fd(), line.as_bytes())?;
    }
    // Closing the write end sends EOF to the read end so BufReader stops.
    drop(w_fd);

    // SAFETY: r_fd.into_raw_fd() consumes the OwnedFd, transferring ownership
    // to File which will close the fd on drop — no double-close.
    let file = unsafe { std::fs::File::from_raw_fd(r_fd.into_raw_fd()) };
    let reader = std::io::BufReader::new(file);

    println!("Lines read via BufReader:");
    for line in reader.lines() {
        println!("  {}", line.context("read line")?);
    }
    Ok(())
}
