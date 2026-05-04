//! TLPI §49 (supplement) — Secret memory via `memfd_secret(2)` (Linux 5.14+).
//!
//! `memfd_secret` creates an anonymous fd backed by memory that the kernel
//! itself cannot read — the pages are excluded from the kernel's direct-map
//! (on x86-64) and are visible only in the calling process's page tables. This
//! is the strongest in-process memory isolation available without hardware
//! enclaves. Typical use: key material, password buffers.
//!
//! The fd must be `ftruncate`-d to the desired size before `mmap`.
//!
//! Usage: `memfd_secret`
use anyhow::{Context, Result, bail};

fn memfd_secret_syscall() -> std::io::Result<i32> {
    // memfd_secret(2) is Linux 5.14+; not wrapped by rustix or nix 0.29.
    let fd = unsafe { libc::syscall(libc::SYS_memfd_secret, 0u32) };
    i32::try_from(fd).map_err(|_| std::io::Error::last_os_error())
}

fn main() -> Result<()> {
    let fd = memfd_secret_syscall().context("memfd_secret")?;

    let size: usize = 4096;
    let size_off = i64::try_from(size).context("size overflow")?;

    // ftruncate sets the size of the secret region before mmap.
    let rc = unsafe { libc::ftruncate(fd, size_off) };
    if rc != 0 {
        bail!("ftruncate: {}", std::io::Error::last_os_error());
    }

    let addr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    anyhow::ensure!(addr != libc::MAP_FAILED, "mmap failed");

    // Write a secret value into the region.
    let secret = b"my_secret_key_material";
    unsafe {
        std::ptr::copy_nonoverlapping(secret.as_ptr(), addr.cast::<u8>(), secret.len());
    }
    let read_back = unsafe { std::slice::from_raw_parts(addr.cast::<u8>(), secret.len()) };
    anyhow::ensure!(read_back == secret, "secret memory mismatch");

    println!("memfd_secret: wrote and read back {} bytes", secret.len());
    println!("fd={fd}, addr={addr:p}");

    // Explicitly zero before unmap (best-practice for secrets).
    unsafe { std::ptr::write_bytes(addr.cast::<u8>(), 0, size) };
    unsafe { libc::munmap(addr, size) };
    unsafe { libc::close(fd) };
    println!("secret memory unmapped and fd closed");
    Ok(())
}
