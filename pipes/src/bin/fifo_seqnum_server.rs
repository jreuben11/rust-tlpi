//! TLPI §44.7 — FIFO-based sequence-number server `[D]`.
//!
//! Creates `/tmp/seqnum_sv`, loops reading 8-byte requests `(pid: i32, seq_len: i32)`,
//! opens the client's FIFO, writes a 4-byte response `(seq_num: i32)`.
//!
//! Usage: `fifo_seqnum_server`  (run before `fifo_seqnum_client`)
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};

use anyhow::{Context, Result, anyhow};
use nix::errno::Errno;
use nix::sys::signal::{SigHandler, Signal, signal};
use nix::sys::stat::Mode;
use nix::unistd::mkfifo;

const SERVER_FIFO: &str = "/tmp/seqnum_sv";

fn main() -> Result<()> {
    // SAFETY: SIG_IGN is a valid signal disposition; ignoring SIGPIPE lets us
    // detect broken-client-pipe via a failed write rather than dying.
    unsafe { signal(Signal::SIGPIPE, SigHandler::SigIgn) }.expect("signal");

    let path = std::path::Path::new(SERVER_FIFO);
    if let Err(e) = mkfifo(path, Mode::from_bits_truncate(0o620))
        && e != Errno::EEXIST
    {
        return Err(anyhow!("mkfifo {SERVER_FIFO}: {e}"));
    }

    // Open for reading; blocks until the first writer connects.
    let server_rd = OpenOptions::new()
        .read(true)
        .open(SERVER_FIFO)
        .context("open server FIFO (read)")?;

    // Dummy write-only fd prevents EOF when all clients have disconnected.
    let _dummy_wr = OpenOptions::new()
        .write(true)
        .open(SERVER_FIFO)
        .context("open server FIFO (write)")?;

    let mut reader = server_rd;
    let mut seq_num: i32 = 0;

    loop {
        let mut buf = [0u8; 8];
        if let Err(e) = reader.read_exact(&mut buf) {
            eprintln!("Error reading request: {e}; discarding");
            continue;
        }
        let pid = i32::from_ne_bytes(buf[0..4].try_into().unwrap());
        let seq_len = i32::from_ne_bytes(buf[4..8].try_into().unwrap());

        let client_path = format!("/tmp/seqnum_cl.{pid}");
        let client_wr = match File::options().write(true).open(&client_path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("open {client_path}: {e}");
                continue;
            }
        };

        let mut writer = client_wr;
        if let Err(e) = writer.write_all(&seq_num.to_ne_bytes()) {
            eprintln!("Error writing to FIFO {client_path}: {e}");
        }

        seq_num += seq_len;
    }
}
