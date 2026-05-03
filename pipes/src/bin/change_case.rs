//! TLPI §44 exercise — bidirectional pipe: parent reads stdin, child uppercases, parent echoes.
//!
//! Creates two pipes (outbound: parent→child, inbound: child→parent).
//! Parent reads stdin in 100-byte chunks, writes to outbound, reads from inbound, writes to stdout.
//! Child reads from outbound, converts to uppercase, writes to inbound.
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd};

use anyhow::{Context, Result};
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

#[allow(clippy::similar_names)] // out_rfd/out_wfd and in_rfd/in_wfd are inherently similar (pipe ends)
fn main() -> Result<()> {
    // outbound: parent writes, child reads
    let (out_r, out_w) = pipe().context("pipe outbound")?;
    // inbound: child writes, parent reads
    let (in_r, in_w) = pipe().context("pipe inbound")?;

    // Convert to raw ints (Copy) so both fork arms can reference them.
    let out_rfd = out_r.into_raw_fd();
    let out_wfd = out_w.into_raw_fd();
    let in_rfd = in_r.into_raw_fd();
    let in_wfd = in_w.into_raw_fd();

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Err(e) => {
            unsafe {
                libc::close(out_rfd);
                libc::close(out_wfd);
                libc::close(in_rfd);
                libc::close(in_wfd);
            }
            Err(e).context("fork")
        }
        Ok(ForkResult::Child) => {
            // SAFETY: these fds are valid; child only uses out_rfd and in_wfd.
            unsafe {
                libc::close(out_wfd);
                libc::close(in_rfd);
            }
            // SAFETY: out_rfd and in_wfd are valid and owned by the child after fork.
            let mut reader = unsafe { File::from_raw_fd(out_rfd) };
            let mut writer = unsafe { File::from_raw_fd(in_wfd) };
            let mut buf = [0u8; 100];
            loop {
                let n = reader.read(&mut buf).expect("read outbound");
                if n == 0 {
                    break;
                }
                buf[..n]
                    .iter_mut()
                    .for_each(|b| *b = b.to_ascii_uppercase());
                writer.write_all(&buf[..n]).expect("write inbound");
            }
            // SAFETY: _exit avoids running atexit handlers in the child.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        Ok(ForkResult::Parent { .. }) => {
            // SAFETY: these fds are valid; parent only uses out_wfd and in_rfd.
            unsafe {
                libc::close(out_rfd);
                libc::close(in_wfd);
            }
            // SAFETY: out_wfd and in_rfd are valid and owned by the parent after fork.
            let mut out_writer = unsafe { File::from_raw_fd(out_wfd) };
            let mut in_reader = unsafe { File::from_raw_fd(in_rfd) };
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            let mut buf = [0u8; 100];
            loop {
                let n = stdin.lock().read(&mut buf).context("read stdin")?;
                if n == 0 {
                    break;
                }
                out_writer.write_all(&buf[..n]).context("write outbound")?;
                let n = in_reader.read(&mut buf).context("read inbound")?;
                if n > 0 {
                    stdout.lock().write_all(&buf[..n]).context("write stdout")?;
                }
            }
            Ok(())
        }
    }
}
