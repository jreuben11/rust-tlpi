/// TLPI §50.2 — `mlock(2)`, `munlock(2)`, `mlockall(2)`.
///
/// Locks pages in RAM so they cannot be swapped out.  Requires `CAP_IPC_LOCK`
/// for large regions or `mlockall`; may succeed for small regions within the
/// `RLIMIT_MEMLOCK` soft limit for unprivileged users.
///
/// Usage: `memlock` [num-bytes]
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

    // SAFETY: anonymous MAP_PRIVATE; length > 0.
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

    // SAFETY: addr is a valid mapping of length num_bytes.
    unsafe { mlock(addr, num_bytes).context("mlock")? };
    println!("mlock({num_bytes}) succeeded — pages pinned in RAM");

    // Touch the pages to ensure they're actually faulted in.
    let slice = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), num_bytes) };
    slice.fill(1);

    // SAFETY: same addr/length as mlock.
    unsafe { munlock(addr, num_bytes).context("munlock")? };
    println!("munlock({num_bytes}) succeeded");

    // Try mlockall(MCL_CURRENT) — may fail for unprivileged users (EPERM).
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
