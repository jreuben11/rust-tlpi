//! Sockets — Unix datagram uppercase server (`ud_ucase_sv`, TLPI §57.4).
//!
//! Binds a `SOCK_DGRAM` Unix socket at `/tmp/ud_ucase`, receives datagrams,
//! uppercases the content, and sends it back to the sender.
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
