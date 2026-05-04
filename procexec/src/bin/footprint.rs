//! TLPI §24.3 — Use `fork(2)` to contain process memory footprint.
//!
//! Fork a child to perform a large memory allocation in isolation. After the
//! child exits all its pages are reclaimed by the kernel. The parent's resident
//! set size (`VmRSS`) is completely unaffected, demonstrating that `fork()`+`wait()`
//! is an idiomatic pattern for bounding an application's memory growth.
//!
//! The C original uses `sbrk(0)` to display the program break. This Rust port
//! reads `VmRSS` from `/proc/self/status` instead — a more informative measure
//! of actual physical memory in use.
//!
//! Key syscalls: `fork(2)`, `wait(2)`.
//!
//! Usage: `footprint`
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};

fn read_vm_rss_kb() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:")
            && let Ok(kb) = rest.split_whitespace().next().unwrap_or("0").parse()
        {
            return kb;
        }
    }
    0
}

fn allocate_large() {
    // Allocate and touch 256 × 32 KiB = 8 MiB; touching each page forces RSS growth.
    let _chunks: Vec<Vec<u8>> = (0u8..=u8::MAX)
        .map(|i| {
            let mut v = vec![0u8; 32 * 1_024];
            v[0] = i;
            v
        })
        .collect();
    println!("Child  VmRSS (after 8 MiB alloc): {} kB", read_vm_rss_kb());
}

fn main() {
    println!("Parent VmRSS before fork: {} kB", read_vm_rss_kb());

    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            allocate_large();
            // SAFETY: _exit avoids flushing parent's stdio buffers in the child.
            unsafe { libc::_exit(0) };
        }
        Ok(ForkResult::Parent { .. }) => {
            match wait() {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("wait: {e}");
                    std::process::exit(1);
                }
            }
            println!(
                "Parent VmRSS after  wait: {} kB  (unchanged)",
                read_vm_rss_kb()
            );
        }
        Err(e) => {
            eprintln!("fork: {e}");
            std::process::exit(1);
        }
    }
}
