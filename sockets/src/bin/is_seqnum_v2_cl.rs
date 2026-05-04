//! Sockets — TCP sequence-number client v2 (`is_seqnum_v2_cl`, TLPI §59.12).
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
