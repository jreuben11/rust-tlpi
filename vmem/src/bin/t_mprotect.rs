//! TLPI §49.3 — `mprotect(2)`: change virtual memory region access permissions.
//!
//! `mprotect(2)` allows an application to change the access protections of
//! an already-mapped region.  The region must be page-aligned and cover
//! complete pages.
//!
//! Common uses:
//! - Guard pages: map a page `PROT_NONE` to catch buffer over/underflows
//!   (the kernel sends `SIGSEGV` on access).
//! - JIT compilation: map `PROT_READ|PROT_WRITE`, write machine code, then
//!   change to `PROT_READ|PROT_EXEC` (W^X — writable XOR executable).
//! - Copy-on-write simulation: downgrade a region to `PROT_READ`, handle
//!   `SIGSEGV`, copy the page, then upgrade back to `PROT_READ|PROT_WRITE`.
//!
//! Key syscalls: `mmap(2)`, `mprotect(2)`, `munmap(2)`.
use anyhow::{Context, Result};
use rustix::mm::{MapFlags, MprotectFlags, ProtFlags, mmap_anonymous, mprotect, munmap};

fn main() -> Result<()> {
    let page_size = rustix::param::page_size();

    // Map read-only: any write attempt before mprotect would generate SIGSEGV.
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
    // Anonymous pages are zero-filled by the kernel on first access.
    println!(
        "Mapped {page_size} bytes read-only; first byte = {}",
        slice[0]
    );

    // Upgrade to read+write: kernel modifies the page-table entry for this VMA.
    // After this call, writes to the region no longer fault.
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
