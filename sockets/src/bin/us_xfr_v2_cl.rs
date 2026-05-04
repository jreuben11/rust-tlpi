//! Sockets — Unix stream client for v2 server (`us_xfr_v2_cl`, TLPI §57.5).
//!
//! Connects to the v2 server, sends its credentials as the first message, then
//! forwards lines from stdin.
//!
//! Usage: `us_xfr_v2_cl`
use std::io::{BufRead as _, IoSlice};
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;
use std::path::Path;

use anyhow::{Context, Result};
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, UCred};
use sockets::unix_connect;

const SOCK_PATH: &str = "/tmp/us_xfr_v2";

fn main() -> Result<()> {
    let fd = unix_connect(Path::new(SOCK_PATH), rustix::net::SocketType::STREAM)
        .context("unix_connect")?;

    // First message: send credentials via SCM_CREDENTIALS.
    let creds = UCred {
        pid: rustix::process::getpid(),
        uid: rustix::process::getuid(),
        gid: rustix::process::getgid(),
    };
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmCredentials(1))];
    let mut cmsg_buf = SendAncillaryBuffer::new(&mut space);
    cmsg_buf.push(SendAncillaryMessage::ScmCredentials(creds));
    rustix::net::sendmsg(
        fd.as_fd(),
        &[IoSlice::new(b".")],
        &mut cmsg_buf,
        SendFlags::empty(),
    )
    .context("sendmsg credentials")?;

    // Send stdin lines normally.
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let mut data = line.context("stdin read")?;
        data.push('\n');
        sockets::writen(fd.as_fd(), data.as_bytes())?;
    }
    Ok(())
}
