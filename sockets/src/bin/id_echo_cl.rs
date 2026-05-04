//! Sockets — UDP echo client (`id_echo_cl`, TLPI §61.1).
//!
//! Demonstrates `AF_INET` datagram (UDP) client connecting to an echo server.
//! UDP is connectionless at the kernel level, but `connect(2)` on a DGRAM
//! socket sets the default peer address so that `send`/`recv` work without
//! specifying an address each time.  This also filters incoming datagrams so
//! that only those from the connected peer are received.
//!
//! Note: UDP provides no delivery guarantees — datagrams may be reordered,
//! duplicated, or dropped.  For this simple test with loopback that is fine.
//!
//! Key syscalls: `socket(2)`, `connect(2)`, `send(2)`, `read(2)`.
//!
//! Usage: `id_echo_cl host port message...`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::SendFlags;
use sockets::inet_connect;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] == "--help" {
        bail!("Usage: {} host port message...", args[0]);
    }
    let msg = args[3..].join(" ");

    // inet_connect for DGRAM sets the default peer address (no actual SYN).
    let fd = inet_connect(&args[1], &args[2], libc::SOCK_DGRAM).context("inet_connect")?;
    rustix::net::send(fd.as_fd(), msg.as_bytes(), SendFlags::empty()).context("send")?;

    let mut buf = [0u8; 4096];
    let n = rustix::io::read(fd.as_fd(), &mut buf).context("recv")?;
    println!("{}", String::from_utf8_lossy(&buf[..n]));
    Ok(())
}
