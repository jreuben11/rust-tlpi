//! `io_uring` supplement — read a file with `IORING_OP_READ`.
//!
//! Demonstrates the minimal `io_uring` lifecycle: create ring → push SQE → submit → drain CQE.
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

    let mut ring = IoUring::new(8).context("io_uring_setup")?;
    let file = File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;
    let mut buf = vec![0u8; 4096];
    let len = u32::try_from(buf.len()).context("buf len")?;

    let read_e = opcode::Read::new(types::Fd(file.as_raw_fd()), buf.as_mut_ptr(), len)
        .build()
        .user_data(0x42);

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
    eprintln!("Read {n} bytes via io_uring IORING_OP_READ");
    Ok(())
}
