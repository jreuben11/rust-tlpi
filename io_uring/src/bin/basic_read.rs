//! `io_uring` supplement — read a file with `IORING_OP_READ` (Linux 5.6+).
//!
//! Demonstrates the minimal `io_uring` lifecycle: setup ring → build SQE → push to
//! submission queue → `io_uring_enter` (submit + wait) → drain completion queue.
//! Unlike `read(2)`, the kernel performs the I/O asynchronously; the calling thread
//! blocks only in `submit_and_wait`, not inside a syscall that holds kernel locks.
//! `user_data` is an opaque cookie echoed back in the CQE so multiple in-flight
//! operations can be matched to their completions without per-fd state.
//!
//! Usage: `basic_read <file>`
use std::fs::File;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};
use io_uring::{IoUring, opcode, types};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} <file>", args[0]);
    }

    // Queue depth 8: the ring's submission and completion queues can each hold 8 entries.
    // The kernel rounds this up to the next power-of-two internally.
    let mut ring = IoUring::new(8).context("io_uring_setup")?;
    let file = File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;
    let mut buf = vec![0u8; 4096];
    let len = u32::try_from(buf.len()).context("buf len")?;

    // Build the SQE: IORING_OP_READ is equivalent to pread(2) at offset 0.
    // The fd is passed as a "fixed" or "normal" fd; here we use the raw OS fd.
    let read_e = opcode::Read::new(types::Fd(file.as_raw_fd()), buf.as_mut_ptr(), len)
        .build()
        .user_data(0x42);

    // SAFETY: file and buf live until submit_and_wait returns.
    unsafe {
        ring.submission().push(&read_e).context("sq push")?;
    }

    // A single io_uring_enter syscall both submits the SQE and blocks until 1 CQE is ready.
    // This is equivalent to submit + poll_wait in one syscall, reducing syscall overhead.
    ring.submit_and_wait(1).context("submit_and_wait")?;

    let cqe = ring.completion().next().context("cq empty")?;
    // CQE result mirrors the return value of the equivalent synchronous syscall:
    // negative errno on failure, byte count on success.
    if cqe.result() < 0 {
        return Err(std::io::Error::from_raw_os_error(-cqe.result()).into());
    }
    let n = usize::try_from(cqe.result()).context("cqe result")?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));
    eprintln!("Read {n} bytes via io_uring IORING_OP_READ");
    Ok(())
}
