//! TLPI §49.6 — `madvise(MADV_DONTNEED)`: hint the kernel to reclaim pages.
//!
//! `madvise(2)` provides hints to the kernel about how a virtual memory region
//! will be used.  `MADV_DONTNEED` tells the kernel "I no longer need the current
//! contents of this range; you may free the physical pages."
//!
//! Key behaviour on Linux (different from POSIX spec!):
//! - The virtual address range remains mapped and accessible.
//! - The physical pages are released immediately (unlike some BSDs).
//! - The *next read* triggers a page fault, and the kernel serves a zero-filled
//!   page — so the application sees zeros after `MADV_DONTNEED`.
//!
//! This is used by `malloc` implementations to release memory back to the OS
//! for large allocations (e.g. `free(3)` on glibc for `mmap`-allocated chunks).
//!
//! Key syscalls: `mmap(2)`, `madvise(2)`, `munmap(2)`.
use anyhow::{Context, Result};
use rustix::mm::{Advice, MapFlags, ProtFlags, madvise, mmap_anonymous, munmap};

fn main() -> Result<()> {
    let page_size = rustix::param::page_size();

    // SAFETY: anonymous private mapping; non-zero length; null hint means kernel chooses address.
    let addr = unsafe {
        mmap_anonymous(
            std::ptr::null_mut(),
            page_size,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::PRIVATE,
        )
        .context("mmap_anonymous")?
    };

    let slice = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), page_size) };

    // Write a known value to ensure the page is faulted in and dirtied.
    slice[0] = 0xAB;
    println!("Before MADV_DONTNEED: slice[0] = {:#04x}", slice[0]);

    // MADV_DONTNEED on Linux immediately releases the physical page backing addr.
    // The virtual address remains valid — the next access triggers a fresh page fault.
    // SAFETY: addr is a valid page-aligned mapping; MADV_DONTNEED is harmless.
    unsafe { madvise(addr, page_size, Advice::LinuxDontNeed).context("madvise")? };

    // The page fault on this read allocates a new zero-filled page; 0xAB is gone.
    println!(
        "After  MADV_DONTNEED: slice[0] = {:#04x} (kernel zeroed the page)",
        slice[0]
    );

    // SAFETY: addr from mmap with matching length.
    unsafe { munmap(addr, page_size).context("munmap")? };

    Ok(())
}
