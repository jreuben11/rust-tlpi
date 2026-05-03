//! `io_uring` supplement — ring fd registration (`IORING_REGISTER_RING_FDS`, kernel ≥ 5.18).
//!
//! Registers the ring's own fd with the kernel so subsequent `io_uring_enter` calls
//! can skip the fd-lookup overhead. After registration, reads a file to confirm the
//! ring still operates correctly.
//!
//! Usage: `registered_ring <file>`
use std::fs::File;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result, bail};
use io_uring::{IoUring, opcode, types};

// IORING_REGISTER_RING_FDS = 20 (stable since kernel 5.18, kernel UAPI header).
const IORING_REGISTER_RING_FDS: u32 = 20;

// Mirrors `struct io_uring_rsrc_update` from the kernel UAPI header.
#[repr(C)]
struct IoUringRsrcUpdate {
    offset: u32, // slot to use; u32::MAX = kernel picks
    resv: u32,
    data: u64, // fd to register
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        bail!("Usage: {} <file>", args[0]);
    }

    let mut ring = IoUring::new(8).context("io_uring_setup")?;
    let ring_fd = ring.as_raw_fd();

    let mut update = IoUringRsrcUpdate {
        offset: u32::MAX, // kernel assigns a slot
        resv: 0,
        data: u64::from(ring_fd.unsigned_abs()),
    };

    // SAFETY: update is a valid IoUringRsrcUpdate on the stack for the syscall duration.
    let reg_idx = unsafe {
        libc::syscall(
            libc::SYS_io_uring_register,
            ring_fd,
            IORING_REGISTER_RING_FDS,
            std::ptr::addr_of_mut!(update).cast::<libc::c_void>(),
            1u32,
        )
    };
    if reg_idx < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    println!("Ring fd {ring_fd} registered at slot {reg_idx}");

    // Confirm the ring still works normally after registration.
    let file = File::open(&args[1]).with_context(|| format!("open {}", args[1]))?;
    let mut buf = vec![0u8; 4096];
    let len = u32::try_from(buf.len()).context("buf len")?;

    let read_e = opcode::Read::new(types::Fd(file.as_raw_fd()), buf.as_mut_ptr(), len)
        .build()
        .user_data(0x44);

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
    eprintln!("Read {n} bytes after ring registration");
    print!("{}", String::from_utf8_lossy(&buf[..n]));
    Ok(())
}
