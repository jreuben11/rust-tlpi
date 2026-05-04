//! Sockets — Unix stream client for v2 server (`us_xfr_v2_cl`, TLPI §57.5).
//!
//! Extends `us_xfr_cl` by sending `SCM_CREDENTIALS` as the first message after
//! connecting, letting the server verify the client's identity before processing
//! data.  This pattern is used by D-Bus and other IPC frameworks to authenticate
//! clients without a separate authentication protocol.
//!
//! The credential message is sent via `sendmsg` with a `SCM_CREDENTIALS`
//! control message; subsequent data is sent with the simpler `writen` helper.
//!
//! Key syscalls: `connect(2)`, `sendmsg(2)` (with credentials), `write(2)`.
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
