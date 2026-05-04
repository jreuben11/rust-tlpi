//! TLPI §44.7 — FIFO-based sequence-number server `[D]`.
//!
//! Named FIFOs (special files created with `mkfifo(3)`) allow unrelated
//! processes to communicate via a path in the filesystem. This server owns a
//! well-known FIFO (`/tmp/seqnum_sv`) that any client can find by name.
//! Each client creates its own private FIFO keyed by PID, sends `(pid, seq_len)`
//! to the server, and waits for the server to open and write the sequence number
//! back. The "dummy" write-end fd prevents the server's `read(2)` from returning
//! EOF when the last client disconnects.
//!
//! Key syscalls: `mkfifo(3)`, `open(2)`, `read(2)`, `write(2)`.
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
    // Without `SIG_IGN`, writing to a FIFO whose read end has been closed
    // delivers `SIGPIPE` which terminates the server. Ignoring it means
    // `write(2)` returns `EPIPE` instead, which we can handle gracefully.
    // SAFETY: SIG_IGN is a valid signal disposition.
    unsafe { signal(Signal::SIGPIPE, SigHandler::SigIgn) }.expect("signal");

    let path = std::path::Path::new(SERVER_FIFO);
    if let Err(e) = mkfifo(path, Mode::from_bits_truncate(0o620))
        && e != Errno::EEXIST
    {
        return Err(anyhow!("mkfifo {SERVER_FIFO}: {e}"));
    }

    // `open(2)` on a FIFO for `O_RDONLY` blocks until at least one writer
    // opens the same FIFO, enforcing the rendezvous between endpoints.
    let server_rd = OpenOptions::new()
        .read(true)
        .open(SERVER_FIFO)
        .context("open server FIFO (read)")?;

    // Holding a write-end fd on the server FIFO prevents the kernel from
    // delivering EOF to `server_rd` when all clients disconnect; without this
    // the server loop would terminate prematurely.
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
