//! Sockets — send fd + credentials in one `sendmsg` (`scm_multi_send`, TLPI §61.13).
//!
//! Opens the file named on the command line, binds to an abstract Unix stream
//! socket, accepts one connection, and sends both the fd and the process's
//! credentials as ancillary data in a single `sendmsg` call.
//!
//! Packing multiple control messages into one `sendmsg` is more efficient than
//! two separate calls and ensures the receiver sees them atomically in the same
//! `recvmsg`.  The `SendAncillaryBuffer` built by pushing two entries produces
//! a correctly formatted `cmsghdr` chain for the kernel.
//!
//! Key syscalls: `sendmsg(2)` with `SCM_RIGHTS` + `SCM_CREDENTIALS` cmsg.
//!
//! Usage: `scm_multi_send <file>`
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, UCred};

const ABSTRACT_NAME: &[u8] = b"\0rust_tlpi_scm_multi";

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

    let fds = [file.as_fd()];
    let creds = UCred {
        pid: rustix::process::getpid(),
        uid: rustix::process::getuid(),
        gid: rustix::process::getgid(),
    };
    let mut space =
        [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1), ScmCredentials(1))];
    let mut cmsg_buf = SendAncillaryBuffer::new(&mut space);
    cmsg_buf.push(SendAncillaryMessage::ScmRights(&fds));
    cmsg_buf.push(SendAncillaryMessage::ScmCredentials(creds));
    rustix::net::sendmsg(
        cl_fd.as_fd(),
        &[IoSlice::new(b".")],
        &mut cmsg_buf,
        SendFlags::empty(),
    )
    .context("sendmsg")?;
    println!("Sent fd for '{}' and credentials", args[1]);
    Ok(())
}
