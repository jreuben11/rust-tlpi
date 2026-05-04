//! Sockets — receive process credentials via `SCM_CREDENTIALS` (`scm_cred_recv`, TLPI §61.13).
//!
//! `SCM_CREDENTIALS` is a Linux-specific ancillary data type that delivers the
//! sender's PID, UID, and GID alongside a message.  The kernel *verifies* the
//! credentials: an unprivileged process may only send its own real PID, UID,
//! and GID (or 0 for root) — it cannot forge another process's identity.
//!
//! `SO_PASSCRED` must be set on the *receiving* socket to request that the
//! kernel attach credential records.  Without it, `SCM_CREDENTIALS` messages
//! are silently discarded.
//!
//! Key syscalls: `setsockopt(SO_PASSCRED)`, `recvmsg(2)`.
//!
//! Usage: `scm_cred_recv`
use std::io::IoSliceMut;
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_cred";

fn main() -> Result<()> {
    let fd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::DGRAM,
        None,
    )
    .context("socket")?;
    // SO_PASSCRED enables kernel-verified credential delivery for this socket.
    // Must be set before calling recvmsg; affects all subsequent receives.
    rustix::net::sockopt::set_socket_passcred(fd.as_fd(), true).context("SO_PASSCRED")?;
    // Abstract namespace sockets: the name starts with '\0' in the kernel.
    // No socket file appears in the filesystem, so no cleanup is needed.
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::bind(fd.as_fd(), &addr).context("bind")?;
    println!("Waiting for credentials on abstract socket...");

    // cmsg_space! computes the size needed for one ScmCredentials control message.
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmCredentials(1))];
    let mut cmsg_buf = RecvAncillaryBuffer::new(&mut space);
    let mut buf = [0u8; 256];
    rustix::net::recvmsg(
        fd.as_fd(),
        &mut [IoSliceMut::new(&mut buf)],
        &mut cmsg_buf,
        RecvFlags::empty(),
    )
    .context("recvmsg")?;

    // Drain the ancillary buffer to extract SCM_CREDENTIALS records.
    for msg in cmsg_buf.drain() {
        if let RecvAncillaryMessage::ScmCredentials(ucred) = msg {
            let pid: i32 = ucred.pid.as_raw_nonzero().get();
            let uid: u32 = ucred.uid.as_raw();
            let gid: u32 = ucred.gid.as_raw();
            println!("Received credentials: pid={pid} uid={uid} gid={gid}");
        }
    }
    Ok(())
}
