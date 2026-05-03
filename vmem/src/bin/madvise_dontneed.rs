/// TLPI §49.6 — `madvise(MADV_DONTNEED)`: hint the kernel to drop pages.
///
/// After `MADV_DONTNEED`, reading the region returns zero-pages; the
/// virtual address range remains valid but the physical pages are released.
use anyhow::{Context, Result};
use rustix::mm::{Advice, MapFlags, ProtFlags, madvise, mmap_anonymous, munmap};

fn main() -> Result<()> {
    let page_size = rustix::param::page_size();

    // SAFETY: anonymous private mapping; non-zero length.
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

    // Write a known value.
    slice[0] = 0xAB;
    println!("Before MADV_DONTNEED: slice[0] = {:#04x}", slice[0]);

    // SAFETY: addr is a valid page-aligned mapping; MADV_DONTNEED is harmless.
    unsafe { madvise(addr, page_size, Advice::LinuxDontNeed).context("madvise")? };

    // After DONTNEED, Linux returns zero-filled pages on next access.
    println!(
        "After  MADV_DONTNEED: slice[0] = {:#04x} (kernel zeroed the page)",
        slice[0]
    );

    // SAFETY: addr from mmap with matching length.
    unsafe { munmap(addr, page_size).context("munmap")? };

    Ok(())
}
