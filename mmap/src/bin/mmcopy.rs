//! TLPI §49.4 — file copy via two `mmap(2)` regions.
//!
//! Two mappings are established: the source file as `MAP_PRIVATE | PROT_READ`, and
//! the destination file as `MAP_SHARED | PROT_READ | PROT_WRITE`. A `copy_from_slice`
//! then copies the data entirely in user space — the kernel writes dirty pages from the
//! shared destination mapping back to the file automatically (writeback via `msync` or
//! at `munmap` time). No explicit `write(2)` loop is needed.
//! `ftruncate(2)` must pre-extend the destination file to the source length before
//! mapping it, because `mmap` cannot extend a file — mapping past EOF causes SIGBUS.
//!
//! Usage: `mmcopy src dst`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, ftruncate, open, stat};
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} src dst", args[0]);

    let src_path = &args[1];
    let dst_path = &args[2];

    let src_fd = open(src_path, OFlags::RDONLY, Mode::empty())
        .with_context(|| format!("opening {src_path}"))?;
    let st = stat(src_path).context("stat")?;
    let len = usize::try_from(st.st_size).context("file too large")?;

    if len == 0 {
        std::fs::File::create(dst_path).context("create empty dst")?;
        println!("Copied 0 bytes");
        return Ok(());
    }

    let dst_fd = open(
        dst_path,
        OFlags::RDWR | OFlags::CREATE | OFlags::TRUNC,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {dst_path}"))?;
    // ftruncate extends the destination file to `len` bytes (filling with zeros).
    // Without this, accessing any mapped page past the current EOF would deliver SIGBUS.
    ftruncate(dst_fd.as_fd(), len as u64).context("ftruncate dst")?;

    // MAP_PRIVATE for the source: reads don't affect the source file; copy-on-write for writes.
    // SAFETY: both fds are valid; lengths match; offsets are 0.
    let src_addr = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            ProtFlags::READ,
            MapFlags::PRIVATE,
            src_fd.as_fd(),
            0,
        )
        .context("mmap src")?
    };
    // MAP_SHARED for the destination: writes to this mapping are propagated to the file.
    // The kernel marks pages dirty and flushes them to disk during munmap or explicit msync.
    let dst_addr = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::SHARED,
            dst_fd.as_fd(),
            0,
        )
        .context("mmap dst")?
    };

    let src_slice = unsafe { std::slice::from_raw_parts(src_addr.cast::<u8>(), len) };
    let dst_slice = unsafe { std::slice::from_raw_parts_mut(dst_addr.cast::<u8>(), len) };
    // This memcpy-like operation writes through the shared mapping directly into the page cache.
    dst_slice.copy_from_slice(src_slice);

    // SAFETY: addrs from mmap; lengths match.
    unsafe {
        munmap(src_addr, len).context("munmap src")?;
        munmap(dst_addr, len).context("munmap dst")?;
    }

    println!("Copied {len} bytes via mmap");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
