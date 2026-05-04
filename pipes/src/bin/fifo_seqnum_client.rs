//! TLPI §44.8 — FIFO-based sequence-number client `[D]`.
//!
//! Each client creates its own reply FIFO before sending the request; this
//! avoids a TOCTOU race where the server could try to open the client FIFO
//! before the client has created it. The PID-based name ensures uniqueness.
//! Opening the server FIFO for writing blocks until the server is listening,
//! providing implicit synchronisation with no extra signalling.
//!
//! Key syscalls: `mkfifo(3)`, `open(2)`, `write(2)`, `read(2)`.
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

    // Create the reply FIFO before writing the request so the server can
    // immediately open it when it processes our message; the EEXIST check
    // allows re-runs without cleaning up a leftover FIFO from a prior crash.
    let path = std::path::Path::new(&client_fifo);
    if let Err(e) = mkfifo(path, Mode::from_bits_truncate(0o600))
        && e != Errno::EEXIST
    {
        return Err(e).context("mkfifo client FIFO");
    }

    // Opening a FIFO for `O_WRONLY` blocks until the server opens its read
    // end, so this call acts as a synchronisation point with the server.
    let mut server_wr = File::options()
        .write(true)
        .open(SERVER_FIFO)
        .context("open server FIFO")?;

    // The request is a fixed 8-byte little-endian struct: [pid(4), seq_len(4)].
    // Using native-endian bytes is fine since server and client share a host.
    let mut req = [0u8; 8];
    req[0..4].copy_from_slice(&pid.cast_signed().to_ne_bytes());
    req[4..8].copy_from_slice(&seq_len.to_ne_bytes());
    server_wr.write_all(&req).context("write request")?;
    // Closing the write end signals request completion; the server detects the
    // full 8 bytes via `read_exact` rather than relying on framing.
    drop(server_wr);

    // Opening our FIFO for `O_RDONLY` blocks until the server opens it for
    // writing, so this is effectively a wait for the server's response.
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
