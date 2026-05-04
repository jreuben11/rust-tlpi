//! `io_uring` supplement — zero-copy read via `IORING_OP_READ_FIXED` (Linux 5.1+).
//!
//! Normally, for each I/O the kernel must pin and unpin the user-space buffer pages
//! in order to prevent them from being swapped out during the operation. With fixed
//! (registered) buffers, `IORING_REGISTER_BUFFERS` pins the pages once at registration
//! time, so subsequent `ReadFixed`/`WriteFixed` ops skip the per-I/O pin/unpin cycle.
//! This reduces latency and CPU overhead in high-throughput I/O loops.
//!
//! The buffer is identified in the SQE by its `buf_index` (slot in the registered table),
//! not by a pointer — the kernel already has its physical mapping.
//!
//! Usage: `fixed_buffers <file>`
use std::fs::File;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};
use io_uring::{IoUring, opcode, types};

const BUF_SIZE: usize = 4096;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} <file>", args[0]);
    }

    let mut ring = IoUring::new(8).context("io_uring_setup")?;
    let file = File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;

    let mut buf = vec![0u8; BUF_SIZE];
    let len = u32::try_from(BUF_SIZE).context("BUF_SIZE")?;

    // `iovec` is the POSIX scatter-gather structure; `register_buffers` expects a slice of them.
    // Each iov represents one contiguous buffer region to pre-pin with the kernel.
    let iov = libc::iovec {
        iov_base: buf.as_mut_ptr().cast(),
        iov_len: BUF_SIZE,
    };
    // SAFETY: iov points to a valid, aligned buffer live for the ring's lifetime.
    unsafe { ring.submitter().register_buffers(&[iov]) }.context("register_buffers")?;

    // ReadFixed references the pre-registered buffer by its slot index (0), not by pointer.
    // The pointer argument must still match the registered base address — the kernel uses it
    // to compute the offset within the pinned region.
    let read_e = opcode::ReadFixed::new(
        types::Fd(file.as_raw_fd()),
        buf.as_mut_ptr(),
        len,
        0, // buf_index — first (and only) registered buffer
    )
    .build()
    .user_data(0x43);

    // SAFETY: file and buf live until submit_and_wait returns.
    unsafe {
        ring.submission().push(&read_e).context("sq push")?;
    }

    ring.submit_and_wait(1).context("submit_and_wait")?;

    let cqe = ring.completion().next().context("cq empty")?;
    if cqe.result() < 0 {
        return Err(std::io::Error::from_raw_os_error(-cqe.result()).into());
    }
    let n = usize::try_from(cqe.result()).context("cqe result")?;
    print!("{}", String::from_utf8_lossy(&buf[..n]));
    eprintln!("Read {n} bytes via IORING_OP_READ_FIXED (fixed buffer)");

    // Explicit unregister unpins the pages and releases the kernel mapping table entry.
    // Without this, pages stay pinned until the ring is torn down (ring fd close).
    ring.submitter()
        .unregister_buffers()
        .context("unregister_buffers")?;
    Ok(())
}
