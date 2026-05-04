//! Sockets — receive file descriptor via `SCM_RIGHTS`, receiver (`scm_rights_recv`, TLPI §61.13).
//!
//! Connects to the abstract Unix stream socket, receives an open fd from the
//! peer via `SCM_RIGHTS`, and reads the file content through the transferred fd.
//!
//! The received fd is independent of the sender's fd: closing the sender's fd
//! does not invalidate the receiver's copy.  Both fds share the same underlying
//! open file description (same file offset), which is why reading from the
//! received fd reads the file content even though this process never opened it.
//!
//! This mechanism is how privileged helpers (e.g. `systemd-socket-activation`)
//! pass pre-opened privileged fds to unprivileged daemons.
//!
//! Key syscalls: `recvmsg(2)` with `SCM_RIGHTS` control message.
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
