//! TLPI §49.3 — Allocate memory to test `memory.max` cgroup limit `[A]`.
//!
//! When a cgroup's `memory.max` limit is reached, the kernel OOM-kills one or
//! more processes in the cgroup.  This binary allocates a configurable amount
//! of memory (touching every page to ensure physical allocation) so that the
//! process can be placed inside a cgroup with a `memory.max` limit to observe
//! the OOM-killer in action.
//!
//! Usage: `alloc_mem <size_mb>`
//! Example: `alloc_mem 100`  — allocate and touch 100 MiB
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <size_mb>", args[0]);
    }
    let size_mb: usize = args[1].parse().context("invalid size")?;
    let size = size_mb * 1024 * 1024;

    println!("Allocating {size_mb} MiB ({size} bytes)...");

    // Allocate and touch every page to force physical mapping.
    // The Vec ensures memory is freed on drop; touching forces RSS growth.
    let mut buf: Vec<u8> = Vec::with_capacity(size);
    for i in 0..size {
        buf.push(u8::try_from(i % 256).unwrap_or(0));
    }

    println!(
        "Allocated {} bytes (RSS ~{size_mb} MiB); holding...",
        buf.len()
    );
    println!("Press Ctrl-C to exit (or wait for OOM kill if memory.max is set)");

    // Hold the allocation indefinitely.
    loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        // Touch a sample to prevent the OS from reclaiming pages aggressively.
        let _ = buf[buf.len() / 2];
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "allocates large memory; set TLPI_ALLOW_DESTRUCTIVE=1 to run"]
    fn test_alloc_touches_pages() {
        assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok());
        let size = 4 * 1024 * 1024; // 4 MiB
        let mut buf: Vec<u8> = Vec::with_capacity(size);
        for i in 0..size {
            buf.push(u8::try_from(i % 256).unwrap_or(0));
        }
        assert_eq!(buf.len(), size);
        assert_eq!(buf[0], 0);
        assert_eq!(buf[255], 255);
    }
}
