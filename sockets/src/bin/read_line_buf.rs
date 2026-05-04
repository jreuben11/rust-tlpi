//! Sockets — buffered line reader demo (`read_line_buf`, TLPI §61.x).
//!
//! Creates a socket pair, writes lines to one end, reads them back
//! with `std::io::BufReader` — demonstrating buffered I/O over sockets.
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
