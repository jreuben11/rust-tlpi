//! Sockets — `sendfile(2)` zero-copy socket send (`sendfile`, TLPI §61.x).
//!
//! Creates a temporary file, writes some data into it, then uses `sendfile(2)`
//! to transfer the content over a socket pair, demonstrating zero-copy I/O.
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

    // Transfer the file content via sendfile.
    let n = rustix::fs::sendfile(w_fd.as_fd(), in_fd.as_fd(), None, 4096).context("sendfile")?;
    drop(w_fd);

    // Read back from the socket and print.
    let buf = sockets::readn(r_fd.as_fd(), n).context("readn")?;
    let s = String::from_utf8_lossy(&buf);
    print!("Received via sendfile ({n} bytes): {s}");
    Ok(())
}
