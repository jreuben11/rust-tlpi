//! TLPI §44 exercise — bidirectional pipe: parent reads stdin, child uppercases, parent echoes.
//!
//! A single anonymous pipe is unidirectional. To send data in both directions
//! you need two pipes: one for each direction. This pattern demonstrates how a
//! parent and child co-operate using two kernel ring buffers. Deadlock is
//! avoided by keeping read/write chunks small relative to the pipe buffer
//! (64 KiB by default) so neither side blocks waiting for the other.
//!
//! Key syscalls: `pipe(2)`, `fork(2)`, `read(2)`, `write(2)`.
//!
//! Creates two pipes (outbound: parent→child, inbound: child→parent).
//! Parent reads stdin in 100-byte chunks, writes to outbound, reads from
//! inbound, writes to stdout. Child reads from outbound, converts to
//! uppercase, writes to inbound.
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, IntoRawFd};

use anyhow::{Context, Result};
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

/// Convert each byte in `input` to its ASCII uppercase equivalent.
fn to_uppercase_bytes(input: &[u8]) -> Vec<u8> {
    input.iter().map(u8::to_ascii_uppercase).collect()
}

#[allow(clippy::similar_names)] // out_rfd/out_wfd and in_rfd/in_wfd are inherently similar (pipe ends)
fn main() -> Result<()> {
    // outbound: parent writes, child reads (parent→child direction)
    let (out_r, out_w) = pipe().context("pipe outbound")?;
    // inbound: child writes, parent reads (child→parent direction)
    let (in_r, in_w) = pipe().context("pipe inbound")?;

    // `into_raw_fd()` yields a plain `i32`; after fork both the parent and
    // child inherit the same fd numbers, so we must close the unused ends in
    // each process to avoid stale references keeping the pipes open.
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
            // Close the ends the child doesn't own; a stale write-end reference
            // on `out_w` in the child would prevent EOF from reaching the child's
            // reader when the parent closes its write end.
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
                // `read(2)` returns 0 only when all write-ends are closed (EOF).
                if n == 0 {
                    break;
                }
                let upper = to_uppercase_bytes(&buf[..n]);
                writer.write_all(&upper).expect("write inbound");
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

#[cfg(test)]
mod tests {
    use super::to_uppercase_bytes;

    #[test]
    fn test_to_uppercase_bytes_all_lower() {
        assert_eq!(to_uppercase_bytes(b"hello world"), b"HELLO WORLD");
    }

    #[test]
    fn test_to_uppercase_bytes_already_upper() {
        assert_eq!(to_uppercase_bytes(b"HELLO"), b"HELLO");
    }

    #[test]
    fn test_to_uppercase_bytes_mixed() {
        assert_eq!(to_uppercase_bytes(b"Hello World"), b"HELLO WORLD");
    }

    #[test]
    fn test_to_uppercase_bytes_non_alpha_unchanged() {
        assert_eq!(to_uppercase_bytes(b"abc123!@#"), b"ABC123!@#");
    }

    #[test]
    fn test_to_uppercase_bytes_empty() {
        assert_eq!(to_uppercase_bytes(b""), b"");
    }
}
