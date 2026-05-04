//! TLPI §49.4 — `cat(1)` implemented via `mmap(2)` + `write(2)`.
//!
//! Instead of read-then-write, this maps the file's pages into virtual memory with
//! `MAP_PRIVATE | PROT_READ`. The kernel then pages in file data on demand (page faults)
//! as the `write(2)` call scans the mapped region. `MAP_PRIVATE` ensures any speculative
//! kernel read-ahead or copy-on-write modification stays private and never alters the file.
//! For large files this can be faster than read(2) loops because the kernel avoids a
//! user-space bounce buffer — data moves directly from page cache to the output fd.
//!
//! Usage: `mmcat file...`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::io::write;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        let fd =
            open(path, OFlags::RDONLY, Mode::empty()).with_context(|| format!("opening {path}"))?;
        let st = stat(path).with_context(|| format!("stat({path})"))?;
        let len = usize::try_from(st.st_size).with_context(|| format!("file too large: {path}"))?;
        if len == 0 {
            // mmap(2) rejects length 0 with EINVAL; skip empty files explicitly.
            continue;
        }

        // MAP_PRIVATE: modifications are copy-on-write and never written back to the file.
        // PROT_READ only: any attempted write to the mapping triggers SIGSEGV, not file corruption.
        // SAFETY: fd is valid and readable; MAP_PRIVATE means no writes propagate.
        let addr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                ProtFlags::READ,
                MapFlags::PRIVATE,
                fd.as_fd(),
                0,
            )
            .with_context(|| format!("mmap({path})"))?
        };

        // `from_raw_parts` is safe here: addr is page-aligned, len matches the mapping,
        // and the lifetime of `slice` is bounded by the `munmap` below.
        let slice = unsafe { std::slice::from_raw_parts(addr.cast::<u8>(), len) };
        write(rustix::stdio::stdout(), slice).context("write")?;

        // Unmap immediately after write to release virtual address space for the next file.
        // SAFETY: addr was returned by mmap with length `len`.
        unsafe { munmap(addr, len).context("munmap")? };
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
