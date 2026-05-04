//! `io_uring` supplement — linked SQEs with `IOSQE_IO_LINK` (Linux 5.3+).
//!
//! The `IOSQE_IO_LINK` flag on an SQE creates a hard dependency chain: the next SQE
//! in the submission queue is not started until the flagged one completes. If any link
//! in the chain fails, all subsequent linked SQEs are cancelled with `-ECANCELED`.
//! This lets you express write-then-read, open-then-read-then-close, or similar
//! ordered sequences as a single atomic submission without polling between steps.
//!
//! Note: linked SQEs must be submitted in the same `submit` call so the kernel sees
//! the entire chain atomically — submitting them separately breaks the linkage.
//!
//! Usage: `linked_ops`
use std::fs::File;
use std::io::Write as _;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result};
use io_uring::{IoUring, opcode, squeue, types};

fn main() -> Result<()> {
    let mut ring = IoUring::new(8).context("io_uring_setup")?;

    // Write a known payload to a temp file so we have something to read back.
    let payload = b"hello linked io_uring\n";
    let mut tmp = tempfile::NamedTempFile::new().context("tempfile")?;
    tmp.write_all(payload).context("write payload")?;
    tmp.flush().context("flush")?;

    let file = File::open(tmp.path()).context("reopen")?;
    let mut read_buf = vec![0u8; payload.len()];
    let payload_len = u32::try_from(payload.len()).context("payload len")?;
    let read_len = u32::try_from(read_buf.len()).context("read len")?;

    // Write SQE — write the payload again (overwriting offset 0).
    // IO_LINK marks this as the head of a chain; the kernel will not start `read_e`
    // until this write completes (successfully or with an error).
    let write_e = opcode::Write::new(types::Fd(tmp.as_raw_fd()), payload.as_ptr(), payload_len)
        .offset(0)
        .build()
        // IO_LINK: start the next SQE only after this one completes.
        .flags(squeue::Flags::IO_LINK)
        .user_data(0x10);

    // Read SQE — chained: runs only if Write succeeded. No IO_LINK flag here means
    // this is the tail of the chain and will run independently after the write finishes.
    let read_e = opcode::Read::new(types::Fd(file.as_raw_fd()), read_buf.as_mut_ptr(), read_len)
        .offset(0)
        .build()
        .user_data(0x11);

    // Both SQEs must be pushed before submit so the kernel sees the chain atomically.
    // Pushing write first, then read ensures the IO_LINK relationship is preserved.
    // SAFETY: all buffers and fds live until submit_and_wait returns.
    unsafe {
        let mut sq = ring.submission();
        sq.push(&write_e).context("sq push write")?;
        sq.push(&read_e).context("sq push read")?;
    }

    // Wait for 2 CQEs: one for the write, one for the read (or cancelled read).
    ring.submit_and_wait(2).context("submit_and_wait")?;

    let mut cq = ring.completion();
    let write_cqe = cq.next().context("write cqe missing")?;
    let read_cqe = cq.next().context("read cqe missing")?;

    let (w_res, r_res) = (write_cqe.result(), read_cqe.result());
    println!(
        "Write CQE (ud=0x{:x}): result={w_res}",
        write_cqe.user_data()
    );
    println!(
        "Read  CQE (ud=0x{:x}): result={r_res}",
        read_cqe.user_data()
    );

    if w_res < 0 {
        return Err(std::io::Error::from_raw_os_error(-w_res).into());
    }
    if r_res < 0 {
        return Err(std::io::Error::from_raw_os_error(-r_res).into());
    }
    let n = usize::try_from(r_res).context("r_res")?;
    println!("Read back: {}", String::from_utf8_lossy(&read_buf[..n]));
    Ok(())
}
