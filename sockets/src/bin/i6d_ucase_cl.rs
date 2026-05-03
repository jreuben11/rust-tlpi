//! Sockets — IPv6 UDP uppercase client (`i6d_ucase_cl`, TLPI §61.2).
//!
//! Sends a message to the IPv6 uppercase server and prints the response.
//!
//! Usage: `i6d_ucase_cl host port message...`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::{AddressFamily, SendFlags, SocketAddrV6, SocketType};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 || args[1] == "--help" {
        bail!("Usage: {} host port message...", args[0]);
    }
    let host = &args[1];
    let port: u16 = args[2].parse().context("invalid port")?;
    let msg = args[3..].join(" ");

    let addr: std::net::Ipv6Addr = host.parse().context("invalid IPv6 address")?;
    let sv_addr = SocketAddrV6::new(addr, port, 0, 0);

    let fd =
        rustix::net::socket(AddressFamily::INET6, SocketType::DGRAM, None).context("socket")?;
    rustix::net::connect(fd.as_fd(), &sv_addr).context("connect")?;
    rustix::net::send(fd.as_fd(), msg.as_bytes(), SendFlags::empty()).context("send")?;

    let mut buf = [0u8; 4096];
    let n = rustix::io::read(fd.as_fd(), &mut buf).context("recv")?;
    println!("{}", String::from_utf8_lossy(&buf[..n]));
    Ok(())
}
