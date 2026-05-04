//! Sockets — Unix datagram uppercase server (`ud_ucase_sv`, TLPI §57.4).
//!
//! Demonstrates a Unix-domain datagram server.  `SOCK_DGRAM` over `AF_UNIX`
//! provides reliable, ordered, message-boundary-preserving delivery within a
//! single host — unlike UDP which can reorder or drop datagrams.
//!
//! The server removes the socket file on startup in case a previous run left
//! a stale entry.  Without this removal, `bind(2)` would fail with `EADDRINUSE`.
//!
//! `recvfrom` returns the sender's socket path in `src`; the server uses that
//! address with `sendto` to reply.  If the client did not bind to a path,
//! `src` would be empty and no reply could be sent.
//!
//! Key syscalls: `bind(2)`, `recvfrom(2)`, `sendto(2)`.
//!
//! Usage: `ud_ucase_sv`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::net::{RecvFlags, SendFlags};
use sockets::{SockType, unix_bind};

const SOCK_PATH: &str = "/tmp/ud_ucase";
const BUF_SIZE: usize = 512;

fn main() -> Result<()> {
    let _ = std::fs::remove_file(SOCK_PATH);

    let srv_fd = unix_bind(SOCK_PATH.as_ref(), SockType::DGRAM).context("unix_bind")?;
    println!("Datagram server listening on {SOCK_PATH}");

    let mut buf = [0u8; BUF_SIZE];
    loop {
        let (n, _flags, src) = rustix::net::recvfrom(srv_fd.as_fd(), &mut buf, RecvFlags::empty())
            .context("recvfrom")?;
        if n == 0 {
            continue;
        }
        let upper: Vec<u8> = buf[..n].iter().map(u8::to_ascii_uppercase).collect();

        if let Some(addr) = src {
            rustix::net::sendto(srv_fd.as_fd(), &upper, SendFlags::empty(), &addr)
                .context("sendto")?;
        }
    }
}
