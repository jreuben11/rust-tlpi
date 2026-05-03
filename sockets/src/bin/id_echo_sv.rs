//! Sockets — UDP echo server (`id_echo_sv`, TLPI §61.1).
//!
//! Receives UDP datagrams and sends each one back to the sender.
//!
//! Usage: `id_echo_sv <port>`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketAddrV4, SocketType};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} port", args[0]);
    }
    let port: u16 = args[1].parse().context("invalid port")?;

    let fd = rustix::net::socket(AddressFamily::INET, SocketType::DGRAM, None).context("socket")?;
    let addr = SocketAddrV4::new(std::net::Ipv4Addr::UNSPECIFIED, port);
    rustix::net::bind(fd.as_fd(), &addr).context("bind")?;
    let actual_port = rustix::net::getsockname(fd.as_fd())
        .ok()
        .and_then(|a| std::net::SocketAddr::try_from(a).ok())
        .map_or(port, |a| a.port());
    println!("UDP echo server listening on port {actual_port}");

    let mut buf = [0u8; 4096];
    loop {
        let (n, _flags, src) =
            rustix::net::recvfrom(fd.as_fd(), &mut buf, RecvFlags::empty()).context("recvfrom")?;
        if let Some(from) = src {
            rustix::net::sendto(fd.as_fd(), &buf[..n], SendFlags::empty(), &from)
                .context("sendto")?;
        }
    }
}
