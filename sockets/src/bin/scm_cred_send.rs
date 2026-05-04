//! Sockets — send process credentials via `SCM_CREDENTIALS` (`scm_cred_send`, TLPI §61.13).
//!
//! Companion to `scm_cred_recv`.  Connects to the abstract Unix datagram socket
//! and sends one message with `SCM_CREDENTIALS` ancillary data carrying this
//! process's real PID, UID, and GID.
//!
//! The kernel validates the credentials before delivery: the sender may only
//! claim its own real UID/GID (or 0 if privileged).  This prevents impersonation
//! and makes credential passing a trustworthy identity mechanism between processes.
//!
//! Key syscalls: `sendmsg(2)` with `SCM_CREDENTIALS` control message.
//!
//! Usage: `scm_cred_send`
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, UCred};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_cred";

fn main() -> Result<()> {
    let fd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::DGRAM,
        None,
    )
    .context("socket")?;
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::connect(fd.as_fd(), &addr).context("connect")?;

    let creds = UCred {
        pid: rustix::process::getpid(),
        uid: rustix::process::getuid(),
        gid: rustix::process::getgid(),
    };
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmCredentials(1))];
    let mut cmsg_buf = SendAncillaryBuffer::new(&mut space);
    cmsg_buf.push(SendAncillaryMessage::ScmCredentials(creds));
    rustix::net::sendmsg(
        fd.as_fd(),
        &[IoSlice::new(b"hello")],
        &mut cmsg_buf,
        SendFlags::empty(),
    )
    .context("sendmsg")?;
    println!("Credentials sent");
    Ok(())
}
