//! Sockets — TCP sequence-number client v2 (`is_seqnum_v2_cl`, TLPI §59.12).
//!
//! Client for the v2 sequence-number server which demonstrates `SO_REUSEADDR`.
//! Functionally identical to `is_seqnum_cl`; the v2 distinction is on the
//! server side where `SO_REUSEADDR` allows immediate restart after crash.
//!
//! Key syscalls: `connect(2)`, `write(2)`, `read(2)`.
//!
//! Usage: `is_seqnum_v2_cl <host> <port> [seq-len]`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use sockets::{inet_connect, read_line, writen};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || args[1] == "--help" {
        bail!("Usage: {} host port [seq-len]", args[0]);
    }

    let seq_len: u64 = args.get(3).map_or(1, |s| s.parse().unwrap_or(1));
    let fd = inet_connect(&args[1], &args[2], libc::SOCK_STREAM).context("inet_connect")?;
    writen(fd.as_fd(), format!("{seq_len}\n").as_bytes()).context("write")?;
    let response = read_line(fd.as_fd()).context("read")?;
    print!("Sequence number: {response}");
    Ok(())
}
