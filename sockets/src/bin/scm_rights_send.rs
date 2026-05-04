//! Sockets — pass file descriptor via `SCM_RIGHTS`, sender (`scm_rights_send`, TLPI §61.13).
//!
//! Opens the file named on the command line, binds to an abstract Unix stream
//! socket, accepts one connection, and passes the open fd to the peer.
//!
//! Usage: `scm_rights_send <file>`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_rights";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} file", args[0]);
    }

    let file = std::fs::File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;

    let lfd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::STREAM,
        None,
    )
    .context("socket")?;
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(&ABSTRACT_NAME[1..])
        .context("abstract addr")?;
    rustix::net::bind(lfd.as_fd(), &addr).context("bind")?;
    rustix::net::listen(lfd.as_fd(), 5).context("listen")?;
    println!("Waiting for receiver on abstract socket...");

    let cl_fd = rustix::net::accept(lfd.as_fd()).context("accept")?;
    sockets::send_fd(cl_fd.as_fd(), file.as_fd()).context("send_fd")?;
    println!("Sent fd for '{}'", args[1]);
    Ok(())
}
