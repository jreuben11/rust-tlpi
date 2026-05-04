//! TLPI §49 (supplement) — VMA sealing via `mseal(2)` (Linux 6.8+).
//!
//! `mseal(2)` permanently seals a virtual memory area so that its protection
//! and mapping attributes can never be changed in the calling process. After a
//! successful `mseal`, any attempt to `mprotect`, `mmap` over the range, or
//! `munmap` it fails with `EPERM`. This is useful for locking down security-
//! critical code/data pages (e.g., a JIT engine's code segment, or read-only
//! globals) after initial setup, preventing exploitation via mprotect gadgets.
//!
//! Unlike `mprotect(PROT_NONE)`, sealing is irreversible — even root cannot
//! unseal the mapping.
//!
//! Usage: `mseal`
use anyhow::{Context, Result, bail};

fn mseal(addr: *mut libc::c_void, len: libc::size_t) -> std::io::Result<()> {
    // mseal(2) is Linux 6.8+; not yet wrapped by rustix or nix 0.29.
    let rc = unsafe { libc::syscall(libc::SYS_mseal, addr, len, 0u64) };
    if rc != 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn main() -> Result<()> {
    let page_size_raw = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    anyhow::ensure!(page_size_raw > 0, "sysconf(_SC_PAGESIZE) failed");
    let page_size = usize::try_from(page_size_raw).context("page_size overflow")?;

    // Probe mseal availability before allocating the mapping.
    {
        let probe = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                page_size,
                libc::PROT_NONE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        if probe != libc::MAP_FAILED {
            let rc = unsafe { libc::syscall(libc::SYS_mseal, probe, page_size, 0u64) };
            unsafe { libc::munmap(probe, page_size) };
            if rc != 0 {
                let err = std::io::Error::last_os_error();
                if err.raw_os_error() == Some(libc::ENOSYS) {
                    println!("mseal not available on this kernel (ENOSYS) — skipping demo");
                    return Ok(());
                }
            }
        }
    }

    // Allocate one anonymous read-write page.
    let addr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            page_size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    anyhow::ensure!(addr != libc::MAP_FAILED, "mmap failed");

    // Write a sentinel value before sealing.
    unsafe { *addr.cast::<u8>() = 0xAB };
    println!("Before seal: byte = {:#04x}", unsafe { *addr.cast::<u8>() });

    mseal(addr, page_size).context("mseal")?;
    println!("mseal succeeded: VMA is now permanently sealed");

    // Attempt to change protection — must fail with EPERM after mseal.
    let rc = unsafe { libc::mprotect(addr, page_size, libc::PROT_READ) };
    if rc == 0 {
        bail!("mprotect succeeded unexpectedly after mseal");
    }
    let err = std::io::Error::last_os_error();
    println!(
        "mprotect after seal returned error: {} ({})",
        err,
        err.raw_os_error().unwrap_or(-1)
    );
    anyhow::ensure!(
        err.raw_os_error() == Some(libc::EPERM),
        "expected EPERM, got {err}"
    );

    // Data is still readable (seal doesn't change current permissions).
    println!("After  seal: byte = {:#04x}", unsafe { *addr.cast::<u8>() });
    println!("mseal demo complete");
    Ok(())
}
