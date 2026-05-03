/// TLPI §49.3 — `mprotect(2)`: change region access permissions.
///
/// Maps an anonymous page, starts read-only, then upgrades to read-write.
use anyhow::{Context, Result};
use rustix::mm::{MapFlags, MprotectFlags, ProtFlags, mmap_anonymous, mprotect, munmap};

fn main() -> Result<()> {
    let page_size = rustix::param::page_size();

    // SAFETY: anonymous MAP_PRIVATE, non-zero length, no fd.
    let addr = unsafe {
        mmap_anonymous(
            std::ptr::null_mut(),
            page_size,
            ProtFlags::READ,
            MapFlags::PRIVATE,
        )
        .context("mmap_anonymous")?
    };

    let slice = unsafe { std::slice::from_raw_parts(addr.cast::<u8>(), page_size) };
    println!(
        "Mapped {page_size} bytes read-only; first byte = {}",
        slice[0]
    );

    // Upgrade to read+write.
    // SAFETY: addr is a valid page-aligned mapping; length unchanged.
    unsafe {
        mprotect(addr, page_size, MprotectFlags::READ | MprotectFlags::WRITE)
            .context("mprotect(READ|WRITE)")?;
    }

    let slice_mut = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), page_size) };
    slice_mut[0] = 42;
    println!(
        "After mprotect(READ|WRITE), wrote 42; read back = {}",
        slice_mut[0]
    );

    // SAFETY: addr from mmap with matching length.
    unsafe { munmap(addr, page_size).context("munmap")? };

    Ok(())
}
