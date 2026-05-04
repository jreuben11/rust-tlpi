//! Sockets — TCP echo server, concurrent thread-per-client (`is_echo_v2_sv`, TLPI §59.11).
//!
//! Usage: `is_echo_v2_sv <port>`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use sockets::{Error, inet_listen, read_line, writen};

fn handle_client(cl_fd: &rustix::fd::OwnedFd) {
    let fd = cl_fd.as_fd();
    loop {
        let line = match read_line(fd) {
            Ok(l) => l,
            Err(Error::ConnectionClosed) => break,
            Err(e) => {
                eprintln!("read: {e}");
                break;
            }
        };
        if let Err(e) = writen(fd, line.as_bytes()) {
            eprintln!("write: {e}");
            break;
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} port", args[0]);
    }

    let (lfd, port) = inet_listen(&args[1], 10).context("inet_listen")?;
    println!("Listening on port {port}");

    loop {
        let cl_fd = rustix::net::accept(lfd.as_fd()).context("accept")?;
        std::thread::spawn(move || handle_client(&cl_fd));
    }
}
