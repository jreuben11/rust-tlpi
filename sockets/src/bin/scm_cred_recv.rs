//! Sockets — receive process credentials via `SCM_CREDENTIALS` (`scm_cred_recv`, TLPI §61.13).
//!
//! Binds to an abstract Unix datagram socket with `SO_PASSCRED`, receives one
//! message, and prints the sender's pid/uid/gid from the ancillary data.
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
    // SO_PASSCRED lets the kernel verify and deliver sender credentials.
    rustix::net::sockopt::set_socket_passcred(fd.as_fd(), true).context("SO_PASSCRED")?;
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::bind(fd.as_fd(), &addr).context("bind")?;
    println!("Waiting for credentials on abstract socket...");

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
