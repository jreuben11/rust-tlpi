//! TLPI §44.8 — FIFO-based sequence-number client `[D]`.
//!
//! Creates a private FIFO `/tmp/seqnum_cl.{pid}`, sends an 8-byte request to
//! the server, then reads back a 4-byte `seq_num` and prints it.
//!
//! Usage: `fifo_seqnum_client [seq-len]`  (requires `fifo_seqnum_server` running)
use std::fs::File;
use std::io::{Read, Write};

use anyhow::{Context, Result};
use nix::errno::Errno;
use nix::sys::stat::Mode;
use nix::unistd::mkfifo;

const SERVER_FIFO: &str = "/tmp/seqnum_sv";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let seq_len: i32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);

    let pid = std::process::id();
    let client_fifo = format!("/tmp/seqnum_cl.{pid}");

    // Create our FIFO before sending the request to avoid a race.
    let path = std::path::Path::new(&client_fifo);
    if let Err(e) = mkfifo(path, Mode::from_bits_truncate(0o600))
        && e != Errno::EEXIST
    {
        return Err(e).context("mkfifo client FIFO");
    }

    // Open server FIFO for writing (blocks until server opens for reading).
    let mut server_wr = File::options()
        .write(true)
        .open(SERVER_FIFO)
        .context("open server FIFO")?;

    // Build and send request: pid (i32 LE) + seq_len (i32 LE).
    let mut req = [0u8; 8];
    req[0..4].copy_from_slice(&pid.cast_signed().to_ne_bytes());
    req[4..8].copy_from_slice(&seq_len.to_ne_bytes());
    server_wr.write_all(&req).context("write request")?;
    drop(server_wr);

    // Open our FIFO for reading; blocks until server writes the response.
    let mut client_rd = File::options()
        .read(true)
        .open(&client_fifo)
        .context("open client FIFO")?;

    let mut resp = [0u8; 4];
    client_rd.read_exact(&mut resp).context("read response")?;
    let seq_num = i32::from_ne_bytes(resp);
    println!("{seq_num}");

    std::fs::remove_file(&client_fifo).ok();
    Ok(())
}
