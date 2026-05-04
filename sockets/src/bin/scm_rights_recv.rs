//! Sockets — receive file descriptor via `SCM_RIGHTS`, receiver (`scm_rights_recv`, TLPI §61.13).
//!
//! Connects to the abstract Unix stream socket, receives an open fd from the
//! peer, and reads and prints the first 1024 bytes through that fd.
//!
//! Usage: `scm_rights_recv`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_rights";

fn main() -> Result<()> {
    let fd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        None,
    )
    .context("socket")?;
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::connect(fd.as_fd(), &addr).context("connect")?;

    let received_fd = sockets::recv_fd(fd.as_fd()).context("recv_fd")?;
    let mut buf = vec![0u8; 1024];
    let n = rustix::io::read(received_fd.as_fd(), &mut buf).context("read received fd")?;
    let text = String::from_utf8_lossy(&buf[..n]);
    print!("{text}");
    println!("\n[Read {n} bytes through received fd]");
    Ok(())
}
