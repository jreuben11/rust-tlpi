//! TLPI — `process_madvise(2)`: cross-process memory advice via pidfd (Linux 5.10).
//!
//! `madvise(2)` lets a process advise the kernel about its own memory usage patterns.
//! `process_madvise(2)` extends this to target *another* process identified by a pidfd,
//! enabling memory managers (e.g., `systemd-oomd`, Android LMKD) to suggest eviction
//! strategies for processes under memory pressure without their cooperation.
//! `MADV_COLD` (hint 20) marks pages as cold so the reclaimer prioritises evicting them.
//! `MADV_PAGEOUT` (hint 21) forcibly swaps them out immediately.
//! Requires `CAP_SYS_NICE` for cross-process use; the caller must have ptrace access.
//!
//! Usage: `process_madvise [pid]`
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result};
use rustix::process::{Pid, PidfdFlags, pidfd_open};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let pid = if args.len() >= 2 {
        let raw: i32 = args[1].parse().context("pid")?;
        Pid::from_raw(raw).ok_or_else(|| anyhow::anyhow!("invalid pid {raw}"))?
    } else {
        rustix::process::getpid()
    };

    let pidfd = pidfd_open(pid, PidfdFlags::empty()).context("pidfd_open")?;

    // process_madvise takes an iovec array describing the virtual address ranges to advise.
    // vlen=0 with a dummy iovec is used here purely to test that the syscall is reachable;
    // it avoids needing to know valid VA ranges of the target process.
    let iov = libc::iovec {
        iov_base: std::ptr::null_mut(),
        iov_len: 0,
    };
    // SAFETY: pidfd is a valid open file descriptor; iov is a valid zero-length iovec.
    // process_madvise is invoked via raw syscall because rustix/nix have no wrapper yet.
    let ret = unsafe {
        libc::syscall(
            libc::SYS_process_madvise,
            pidfd.as_raw_fd(),
            std::ptr::addr_of!(iov),
            0usize, // vlen=0 means no specific ranges; just test the syscall
            libc::MADV_COLD,
            0u32, // flags (reserved, must be 0)
        )
    };

    if ret == -1 {
        let errno = std::io::Error::last_os_error();
        // Some kernels return EINVAL for vlen=0 rather than succeeding silently;
        // this still proves the syscall number is valid and the kernel supports it.
        if errno.raw_os_error() == Some(libc::EINVAL) {
            println!("process_madvise returned EINVAL for vlen=0 (syscall available)");
            return Ok(());
        }
        // EPERM is returned when the caller lacks CAP_SYS_NICE for a cross-process advise.
        // The syscall exists and is functional; only the capability is missing.
        if errno.raw_os_error() == Some(libc::EPERM) {
            println!("process_madvise returned EPERM (syscall available, capability required)");
            return Ok(());
        }
        return Err(anyhow::anyhow!("process_madvise: {errno}"));
    }
    println!(
        "process_madvise(MADV_COLD) succeeded for pid {}",
        pid.as_raw_nonzero()
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
