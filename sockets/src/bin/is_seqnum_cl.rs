//! Sockets — TCP sequence-number client (`is_seqnum_cl`, TLPI §60.1).
//!
//! Demonstrates a simple request/response protocol over TCP.  The client sends
//! a text line containing a count ("n\n"), and the server responds with a text
//! line containing the allocated sequence number.
//!
//! Text-based line protocols (like HTTP/1.0 and SMTP) are easy to debug with
//! `telnet` or `nc`; `read_line` handles the TCP stream framing by scanning
//! for the newline delimiter.
//!
//! Key syscalls: `connect(2)`, `write(2)`, `read(2)`.
//!
//! Usage: `is_seqnum_cl host port [count]`
//! Default count: 1.
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use sockets::{inet_connect, read_line, writen};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || args[1] == "--help" {
        bail!("Usage: {} host port [count]", args[0]);
    }
    let count = args.get(3).map_or("1", String::as_str);

    let fd = inet_connect(&args[1], &args[2], libc::SOCK_STREAM).context("inet_connect")?;
    let req = format!("{count}\n");
    writen(fd.as_fd(), req.as_bytes()).context("writen")?;
    let seq = read_line(fd.as_fd()).context("read_line")?;
    println!("Sequence number: {}", seq.trim());
    Ok(())
}
