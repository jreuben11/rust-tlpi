//! Sockets — Unix stream server with `SO_PASSCRED` (`us_xfr_v2_sv`, TLPI §57.5).
//!
//! Demonstrates server-side credential checking on a Unix-domain stream socket.
//! `SO_PASSCRED` is set on each accepted connected socket (not the listener).
//! When enabled, the kernel attaches kernel-verified `SCM_CREDENTIALS` data to
//! the first message from the peer, regardless of whether the peer explicitly
//! sends credentials.
//!
//! The server reads and logs the client's PID, UID, and GID before processing
//! any data — enabling access control decisions without a higher-level auth
//! protocol.  This is how `sudo` and D-Bus verify caller identity over IPC.
//!
//! Key syscalls: `setsockopt(SO_PASSCRED)`, `recvmsg(2)`.
//!
//! Usage: `us_xfr_v2_sv`
use std::io::IoSliceMut;
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;
use std::path::Path;

use anyhow::{Context, Result};
use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};
use sockets::{Error, unix_bind, writen};

const SOCK_PATH: &str = "/tmp/us_xfr_v2";

fn main() -> Result<()> {
    let _ = std::fs::remove_file(SOCK_PATH);

    let lfd = unix_bind(Path::new(SOCK_PATH), rustix::net::SocketType::STREAM).context("bind")?;
    rustix::net::listen(lfd.as_fd(), 5).context("listen")?;
    println!("Unix v2 server (SO_PASSCRED) on {SOCK_PATH}");

    loop {
        let cl_fd = rustix::net::accept(lfd.as_fd()).context("accept")?;
        // SO_PASSCRED on the connected socket makes the kernel supply SCM_CREDENTIALS.
        rustix::net::sockopt::set_socket_passcred(cl_fd.as_fd(), true)
            .context("SO_PASSCRED")?;

        // First recvmsg: the client sends one message with SCM_CREDENTIALS ancillary data.
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmCredentials(1))];
        let mut cmsg_buf = RecvAncillaryBuffer::new(&mut space);
        let mut byte = [0u8; 1];
        rustix::net::recvmsg(
            cl_fd.as_fd(),
            &mut [IoSliceMut::new(&mut byte)],
            &mut cmsg_buf,
            RecvFlags::empty(),
        )
        .context("recvmsg")?;
        for msg in cmsg_buf.drain() {
            if let RecvAncillaryMessage::ScmCredentials(ucred) = msg {
                let pid: i32 = ucred.pid.as_raw_nonzero().get();
                let uid: u32 = ucred.uid.as_raw();
                let gid: u32 = ucred.gid.as_raw();
                println!("Client credentials: pid={pid} uid={uid} gid={gid}");
            }
        }

        // Normal data loop.
        loop {
            let line = match sockets::read_line(cl_fd.as_fd()) {
                Ok(l) => l,
                Err(Error::ConnectionClosed) => break,
                Err(e) => return Err(e.into()),
            };
            writen(cl_fd.as_fd(), line.as_bytes())?;
        }
    }
}
