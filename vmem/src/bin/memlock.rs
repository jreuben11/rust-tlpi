//! TLPI §50.2 — `mlock(2)`, `munlock(2)`, `mlockall(2)`.
//!
//! Memory locking prevents pages from being swapped to disk, ensuring they
//! remain in physical RAM.  Useful for:
//! - Real-time processes that cannot tolerate swap-induced latency spikes.
//! - Security-sensitive buffers (cryptographic keys) that must not be written
//!   to a swap partition where they might be read later.
//!
//! Privilege notes:
//! - Unprivileged processes may lock up to `RLIMIT_MEMLOCK` bytes (see
//!   `/proc/sys/vm/mmap_min_addr` and `getrlimit(RLIMIT_MEMLOCK)`).
//! - `CAP_IPC_LOCK` removes the limit; required for `mlockall`.
//!
//! `MCL_ONFAULT` (Linux ≥ 4.4): defer faulting in pages until first access,
//! then lock them — avoids the up-front cost of touching all pages.
//!
//! Key syscalls: `mlock(2)`, `munlock(2)`, `mlockall(2)`, `munlockall(2)`.
//!
//! Usage: `memlock` [num-bytes]
use anyhow::{Context, Result};
use rustix::mm::{
    MapFlags, MlockAllFlags, MlockFlags, ProtFlags, mlock, mlockall, mmap_anonymous, munlock,
    munlockall, munmap,
};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let page_size = rustix::param::page_size();
    let num_bytes: usize = args
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(page_size);

    // SAFETY: anonymous MAP_PRIVATE; length > 0; null hint = kernel-assigned address.
    let addr = unsafe {
        mmap_anonymous(
            std::ptr::null_mut(),
            num_bytes,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::PRIVATE,
        )
        .context("mmap_anonymous")?
    };

    println!("Mapped {num_bytes} bytes at {addr:p}");

    // mlock(2) pins the pages in RAM; the kernel increments the process's
    // locked-memory accounting against RLIMIT_MEMLOCK.
    // SAFETY: addr is a valid mapping of length num_bytes.
    unsafe { mlock(addr, num_bytes).context("mlock")? };
    println!("mlock({num_bytes}) succeeded — pages pinned in RAM");

    // Touch the pages to demonstrate they are accessible (not just mapped).
    let slice = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), num_bytes) };
    slice.fill(1);

    // munlock(2) allows the kernel to swap out the pages again.
    // SAFETY: same addr/length as mlock.
    unsafe { munlock(addr, num_bytes).context("munlock")? };
    println!("munlock({num_bytes}) succeeded");

    // mlockall(MCL_CURRENT) locks all currently mapped pages; MCL_FUTURE
    // would also lock pages mapped after this call.
    match mlockall(MlockAllFlags::CURRENT) {
        Ok(()) => {
            println!("mlockall(MCL_CURRENT) succeeded");
            munlockall().ok();
        }
        Err(e) => {
            println!("mlockall(MCL_CURRENT) failed ({e}) — EPERM expected without CAP_IPC_LOCK");
        }
    }

    // SAFETY: addr from mmap; length unchanged.
    unsafe { munmap(addr, num_bytes).context("munmap")? };

    // Also demonstrate mlock with MlockFlags:
    println!("Note: mlock2 (MCL_ONFAULT) requires kernel 4.4+; use MlockFlags::ON_FAULT");
    let _ = MlockFlags::ONFAULT; // compile-time check that the ONFAULT flag exists

    Ok(())
}
