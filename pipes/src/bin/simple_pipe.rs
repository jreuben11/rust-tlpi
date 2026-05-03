//! TLPI §44.2 — `pipe(2)`, parent writes, child reads.
//!
//! Usage: `simple_pipe <string>`
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd};

use anyhow::{Context, Result, bail};
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} string", args[0]);
    }
    let msg = args[1].as_bytes().to_vec();
    let (read_fd, write_fd) = pipe().context("pipe")?;
    // Convert to raw ints (Copy) so both fork arms can reference them.
    let rfd = read_fd.into_raw_fd();
    let wfd = write_fd.into_raw_fd();

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Err(e) => {
            unsafe {
                libc::close(rfd);
                libc::close(wfd);
            }
            Err(e).context("fork")
        }
        Ok(ForkResult::Child) => {
            // SAFETY: wfd is valid; child doesn't use the write end.
            unsafe { libc::close(wfd) };
            // SAFETY: rfd is valid and exclusively owned in this child after fork.
            let mut reader = unsafe { File::from_raw_fd(rfd) };
            let mut buf = Vec::new();
            reader.read_to_end(&mut buf).expect("read");
            println!("{}", String::from_utf8_lossy(&buf));
            // SAFETY: _exit avoids running atexit handlers in the child.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        Ok(ForkResult::Parent { .. }) => {
            // SAFETY: rfd is valid; parent doesn't use the read end.
            unsafe { libc::close(rfd) };
            // SAFETY: wfd is valid and exclusively owned in the parent after fork.
            let mut writer = unsafe { File::from_raw_fd(wfd) };
            writer.write_all(&msg).context("write")?;
            drop(writer); // close write end → child sees EOF
            wait().context("wait")?;
            Ok(())
        }
    }
}
