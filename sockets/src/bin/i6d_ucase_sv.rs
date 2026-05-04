//! Sockets — IPv6 UDP uppercase server (`i6d_ucase_sv`, TLPI §61.2).
//!
//! Demonstrates `AF_INET6` datagram (UDP) server design.  Because UDP has no
//! connections, the server uses `recvfrom(2)` to obtain the sender's address
//! alongside the data, then `sendto(2)` to reply directly to that address.
//!
//! `Ipv6Addr::UNSPECIFIED` (`::`): bind to all IPv6 interfaces, equivalent to
//! `INADDR_ANY` for IPv4.  On dual-stack systems this may also accept IPv4
//! mapped addresses (`::ffff:x.y.z.w`) depending on `IPV6_V6ONLY` setting.
//!
//! Key syscalls: `socket(2)`, `bind(2)`, `recvfrom(2)`, `sendto(2)`.
//!
//! Usage: `i6d_ucase_sv <port>`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketAddrV6, SocketType};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} port", args[0]);
    }
    let port: u16 = args[1].parse().context("invalid port")?;

    let fd =
        rustix::net::socket(AddressFamily::INET6, SocketType::DGRAM, None).context("socket")?;
    let addr = SocketAddrV6::new(std::net::Ipv6Addr::UNSPECIFIED, port, 0, 0);
    rustix::net::bind(fd.as_fd(), &addr).context("bind")?;
    let actual_port = rustix::net::getsockname(fd.as_fd())
        .ok()
        .and_then(|a| std::net::SocketAddr::try_from(a).ok())
        .map_or(port, |a| a.port());
    println!("IPv6 UDP uppercase server on port {actual_port}");

    let mut buf = [0u8; 4096];
    loop {
        // recvfrom(2) returns data + sender address; unlike recv(2) on a
        // connected socket, this works for connectionless datagram sockets.
        let (n, _flags, src) =
            rustix::net::recvfrom(fd.as_fd(), &mut buf, RecvFlags::empty()).context("recvfrom")?;
        let upper: Vec<u8> = buf[..n].iter().map(u8::to_ascii_uppercase).collect();
        // Only reply if we got a source address (always true for bound DGRAM sockets).
        if let Some(from) = src {
            rustix::net::sendto(fd.as_fd(), &upper, SendFlags::empty(), &from).context("sendto")?;
        }
    }
}
