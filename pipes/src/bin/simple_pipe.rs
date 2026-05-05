//! TLPI §44.2 — Unidirectional anonymous pipe between parent and child.
//!
//! Demonstrates the fundamental pipe pattern: `pipe(2)` creates two file
//! descriptors sharing a kernel ring buffer. After `fork(2)` both ends are
//! duplicated into the child; each process closes the end it does not use so
//! that exactly one writer and one reader own the pipe. The child detects EOF
//! when the parent closes its write end and the buffer drains.
//!
//! Key syscalls: `pipe(2)`, `fork(2)`, `read(2)`, `write(2)`, `waitpid(2)`.
//!
//! Usage: `simple_pipe <string>`
use std::fs::File;
use std::io::Write;
use std::os::fd::{FromRawFd, IntoRawFd};

use anyhow::{Context, Result, bail};
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};
use rustix::pipe::pipe;

/// Drain all bytes from `reader` until EOF; returns the accumulated bytes.
fn read_all(reader: &mut impl std::io::Read) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf)?;
    Ok(buf)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} string", args[0]);
    }
    let msg = args[1].as_bytes().to_vec();
    let (read_fd, write_fd) = pipe().context("pipe")?;
    // `pipe(2)` allocates a kernel buffer (default 64 KiB on Linux) and two
    // file-descriptor slots. Both fds are duplicated across fork, so each
    // process must explicitly close the end it does not own.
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
            // Closing the write end in the child is critical: if any process
            // holds the write end open, `read(2)` on the read end will never
            // return 0 (EOF), causing the child to block forever.
            // SAFETY: wfd is valid; child doesn't use the write end.
            unsafe { libc::close(wfd) };
            // SAFETY: rfd is valid and exclusively owned in this child after fork.
            let mut reader = unsafe { File::from_raw_fd(rfd) };
            let buf = read_all(&mut reader).expect("read");
            println!("{}", String::from_utf8_lossy(&buf));
            // SAFETY: _exit avoids running atexit handlers in the child.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        Ok(ForkResult::Parent { .. }) => {
            // Closing the read end in the parent avoids a spurious extra
            // reference; it also means the child gets SIGPIPE if the parent
            // tries to write after the child exits.
            // SAFETY: rfd is valid; parent doesn't use the read end.
            unsafe { libc::close(rfd) };
            // SAFETY: wfd is valid and exclusively owned in the parent after fork.
            let mut writer = unsafe { File::from_raw_fd(wfd) };
            writer.write_all(&msg).context("write")?;
            // Dropping the writer closes the write fd, sending EOF to the child.
            drop(writer);
            wait().context("wait")?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::read_all;

    #[test]
    fn test_read_all_empty() {
        let mut cursor = std::io::Cursor::new(b"".to_vec());
        assert_eq!(read_all(&mut cursor).unwrap(), b"");
    }

    #[test]
    fn test_read_all_content() {
        let data = b"hello pipe\n";
        let mut cursor = std::io::Cursor::new(data.to_vec());
        assert_eq!(read_all(&mut cursor).unwrap(), data);
    }

    #[test]
    fn test_read_all_binary() {
        let data: Vec<u8> = (0u8..=255).collect();
        let mut cursor = std::io::Cursor::new(data.clone());
        assert_eq!(read_all(&mut cursor).unwrap(), data);
    }
}
