//! Sockets — receive fd + credentials from one `recvmsg` (`scm_multi_recv`, TLPI §61.13).
//!
//! Demonstrates that a single `recvmsg(2)` call can receive multiple independent
//! ancillary data items — here both `SCM_RIGHTS` (an open fd) and
//! `SCM_CREDENTIALS` (process identity) — alongside the normal data payload.
//!
//! Multiple `cmsghdr` entries are concatenated in the ancillary buffer, each
//! with its own `cmsg_level`/`cmsg_type` header.  The `RecvAncillaryBuffer`
//! abstraction from rustix iterates them in order.
//!
//! After receiving the fd via `SCM_RIGHTS`, it becomes a full first-class
//! file descriptor in this process — the same offset, flags, and refcount as
//! the original.  Reading from it works just like a locally-opened file.
//!
//! Key syscalls: `recvmsg(2)` with multiple `cmsghdr` entries.
//!
//! Usage: `scm_multi_recv`
use std::io::IoSliceMut;
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_multi";

fn main() -> Result<()> {
    let fd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        None,
    )
    .context("socket")?;
    // SO_PASSCRED is required to receive SCM_CREDENTIALS from the peer.
    rustix::net::sockopt::set_socket_passcred(fd.as_fd(), true).context("SO_PASSCRED")?;
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::connect(fd.as_fd(), &addr).context("connect")?;

    let mut space =
        [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1), ScmCredentials(1))];
    let mut cmsg_buf = RecvAncillaryBuffer::new(&mut space);
    let mut byte = [0u8; 1];
    rustix::net::recvmsg(
        fd.as_fd(),
        &mut [IoSliceMut::new(&mut byte)],
        &mut cmsg_buf,
        RecvFlags::empty(),
    )
    .context("recvmsg")?;

    for msg in cmsg_buf.drain() {
        match msg {
            RecvAncillaryMessage::ScmRights(mut iter) => {
                if let Some(received_fd) = iter.next() {
                    let mut buf = vec![0u8; 1024];
                    let n =
                        rustix::io::read(received_fd.as_fd(), &mut buf).context("read fd")?;
                    println!(
                        "File content (first {n} bytes): {}",
                        String::from_utf8_lossy(&buf[..n])
                    );
                }
            }
            RecvAncillaryMessage::ScmCredentials(ucred) => {
                let pid: i32 = ucred.pid.as_raw_nonzero().get();
                let uid: u32 = ucred.uid.as_raw();
                let gid: u32 = ucred.gid.as_raw();
                println!("Credentials: pid={pid} uid={uid} gid={gid}");
            }
            _ => {}
        }
    }
    Ok(())
}
