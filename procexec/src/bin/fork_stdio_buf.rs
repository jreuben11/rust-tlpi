//! TLPI §25.1 — stdio buffer duplication hazard after `fork(2)`.
//!
//! User-space I/O buffers are part of the process's memory and are therefore
//! duplicated by `fork(2)`. If data has been written to a buffer but not yet
//! flushed to the kernel, both parent and child inherit the same unflushed bytes
//! and both will flush them — duplicating the output.
//!
//! In C, `printf(3)` uses a fully-buffered stdio when stdout is a pipe or file
//! (as opposed to a terminal, where it is line-buffered). This binary reproduces
//! the same effect in Rust by wrapping stdout in a `BufWriter`, writing a message
//! without flushing, forking, and then letting both processes drop the writer on
//! return. The `write(2)` call goes directly to the kernel and is not buffered,
//! so it appears exactly once regardless.
//!
//! Run with output redirected (`./fork_stdio_buf > out.txt`) to see duplication;
//! with a terminal, line-buffering causes stdout to flush on `\n` before fork.
//!
//! Key syscalls: `fork(2)`, `write(2)`.
//!
//! Usage: `fork_stdio_buf`
use std::io::{BufWriter, Write};

use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};

fn run() {
    // write(2) goes directly to the kernel — never duplicated by fork.
    nix::unistd::write(rustix::stdio::stdout(), b"Ciao\n").ok();

    // BufWriter accumulates bytes in user-space. After fork both processes
    // hold a copy of this buffer and each will flush it on drop.
    let mut buf = BufWriter::new(std::io::stdout());
    writeln!(buf, "Hello world").ok();
    // Intentionally do NOT flush here — demonstrate the duplication.

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // buf drops here, flushing "Hello world\n" for the child.
        }
        Ok(ForkResult::Parent { .. }) => {
            wait().ok();
            // buf drops here, flushing "Hello world\n" for the parent.
        }
        Err(e) => {
            eprintln!("fork: {e}");
            std::process::exit(1);
        }
    }
    // buf is dropped at end of scope in both branches.
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    use std::io::{BufWriter, Write};

    /// Verify `BufWriter` accumulates bytes and only writes on flush/drop.
    #[test]
    fn test_bufwriter_defers_write() {
        let mut storage = Vec::<u8>::new();
        {
            let mut bw = BufWriter::new(&mut storage);
            write!(bw, "Hello world").unwrap();
            // BufWriter not yet flushed — check buffer is non-empty before flush.
            assert!(!bw.buffer().is_empty(), "BufWriter should buffer writes");
            bw.flush().unwrap();
        }
        assert_eq!(storage, b"Hello world");
    }

    #[test]
    fn test_bufwriter_flushes_on_drop() {
        let mut storage = Vec::<u8>::new();
        {
            let mut bw = BufWriter::new(&mut storage);
            write!(bw, "test").unwrap();
            // Still in buffer.
        }
        // Drop of BufWriter flushed to storage.
        assert_eq!(storage, b"test");
    }
}
