//! Sockets — `sendfile(2)` zero-copy socket send (`sendfile`, TLPI §61.x).
//!
//! `sendfile(2)` transfers data directly from one fd to another entirely within
//! the kernel, without copying through a userspace buffer.  This "zero-copy"
//! path avoids two context switches and two memory copies compared to a
//! read/write loop, making it significantly faster for file→socket transfers
//! (e.g., HTTP static file serving).
//!
//! Key properties of `sendfile(2)`:
//! - The source fd must be a regular file (or block device) — not a socket.
//! - The destination fd must be a socket on Linux.
//! - The optional `offset` argument lets the caller control the read position
//!   without changing the fd's file offset (useful for concurrent transfers).
//!
//! Key syscalls: `sendfile(2)`, `socketpair(2)`.
//!
//! Usage: `sendfile`
use std::io::Write as _;
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};

fn main() -> Result<()> {
    // Create a temporary file and write some content.
    let mut tmp = tempfile::NamedTempFile::new().context("tempfile")?;
    tmp.write_all(b"hello from sendfile\n")
        .context("write to tempfile")?;
    tmp.flush().context("flush tempfile")?;

    // Open the file for reading.
    let in_fd = rustix::fs::open(
        tmp.path(),
        rustix::fs::OFlags::RDONLY,
        rustix::fs::Mode::empty(),
    )
    .context("open tempfile")?;

    // Create a connected socket pair (UNIX STREAM).
    let (r_fd, w_fd) = rustix::net::socketpair(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        rustix::net::SocketFlags::CLOEXEC,
        None,
    )
    .context("socketpair")?;

    // sendfile(out_fd, in_fd, offset=None, count): transfer up to 4096 bytes.
    // offset=None means use the fd's own current file position (advances it).
    let n = rustix::fs::sendfile(w_fd.as_fd(), in_fd.as_fd(), None, 4096).context("sendfile")?;
    // Closing the write end causes EOF on the read end of the socket pair.
    drop(w_fd);

    // Read back from the socket and print.
    let buf = sockets::readn(r_fd.as_fd(), n).context("readn")?;
    let s = String::from_utf8_lossy(&buf);
    print!("Received via sendfile ({n} bytes): {s}");
    Ok(())
}
