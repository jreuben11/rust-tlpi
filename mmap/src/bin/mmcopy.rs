/// TLPI §49.4 — File copy via two `mmap` regions.
///
/// Usage: `mmcopy` src dst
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
    ftruncate(dst_fd.as_fd(), len as u64).context("ftruncate dst")?;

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
