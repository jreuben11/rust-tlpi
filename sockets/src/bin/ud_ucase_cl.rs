//! Sockets — Unix datagram uppercase client (`ud_ucase_cl`, TLPI §57.4).
//!
//! Binds its own datagram socket at a unique path, sends a message to the
//! server at `/tmp/ud_ucase`, and prints the uppercased response.
//!
//! Usage: `ud_ucase_cl message`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketAddrUnix, SocketType};

const SV_PATH: &str = "/tmp/ud_ucase";
const BUF_SIZE: usize = 512;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        bail!("Usage: {} message", args[0]);
    }
    let msg = args[1..].join(" ");

    let pid = std::process::id();
    let cl_path = format!("/tmp/ud_ucase_cl_{pid}");
    let _ = std::fs::remove_file(&cl_path);

    let cl_fd =
        rustix::net::socket(AddressFamily::UNIX, SocketType::DGRAM, None).context("socket")?;
    let cl_addr = SocketAddrUnix::new(cl_path.as_str()).context("client addr")?;
    rustix::net::bind(cl_fd.as_fd(), &cl_addr).context("bind")?;

    let sv_addr = SocketAddrUnix::new(SV_PATH).context("server addr")?;
    rustix::net::sendto(cl_fd.as_fd(), msg.as_bytes(), SendFlags::empty(), &sv_addr)
        .context("sendto")?;

    let mut buf = [0u8; BUF_SIZE];
    let (n, _flags, _src) =
        rustix::net::recvfrom(cl_fd.as_fd(), &mut buf, RecvFlags::empty()).context("recvfrom")?;
    println!("{}", String::from_utf8_lossy(&buf[..n]));

    let _ = std::fs::remove_file(&cl_path);
    Ok(())
}
