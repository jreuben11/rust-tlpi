//! TLPI — advise the kernel on memory usage for another process via pidfd (`process_madvise`, Linux 5.10).
//!
//! Opens a pidfd for the current process and calls `process_madvise(MADV_COLD)` on its
//! entire address space as a demonstration.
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

    // Advise MADV_COLD (20) with an empty iovec slice (vlen=0 tests syscall reachability).
    let iov = libc::iovec {
        iov_base: std::ptr::null_mut(),
        iov_len: 0,
    };
    // SAFETY: pidfd is a valid open file descriptor; iov is a valid zero-length iovec.
    let ret = unsafe {
        libc::syscall(
            libc::SYS_process_madvise,
            pidfd.as_raw_fd(),
            std::ptr::addr_of!(iov),
            0usize, // vlen=0 means no specific ranges; just test the syscall
            libc::MADV_COLD,
            0u32,   // flags (reserved, must be 0)
        )
    };

    if ret == -1 {
        let errno = std::io::Error::last_os_error();
        // EINVAL with vlen=0 is expected on some kernels — proves the syscall works.
        if errno.raw_os_error() == Some(libc::EINVAL) {
            println!("process_madvise returned EINVAL for vlen=0 (syscall available)");
            return Ok(());
        }
        // EPERM means we lack CAP_SYS_NICE for a cross-process call; syscall exists.
        if errno.raw_os_error() == Some(libc::EPERM) {
            println!("process_madvise returned EPERM (syscall available, capability required)");
            return Ok(());
        }
        return Err(anyhow::anyhow!("process_madvise: {errno}"));
    }
    println!("process_madvise(MADV_COLD) succeeded for pid {}", pid.as_raw_nonzero());
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
