//! TLPI §49.2 — core `mmap(2)` mechanics: `MAP_SHARED`/`MAP_PRIVATE`, protection flags.
//!
//! `mmap(2)` maps a file (or anonymous memory) into the process's virtual address space.
//! With `MAP_SHARED`, stores to the mapping modify the underlying file (visible to other
//! processes mapping the same file). With `MAP_PRIVATE`, writes are copy-on-write: a
//! private copy of the page is made on the first write, and the original file is unaffected.
//! `ftruncate(2)` ensures the file is large enough before mapping; accessing beyond the
//! actual file length triggers SIGBUS, not SIGSEGV.
//! This program lets you interactively observe how the mapping relates to the file.
//!
//! Usage: `t_mmap file length [r|w]`
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 3, "Usage: {} file length [r|w]", args[0]);

    let path = &args[1];
    let length: usize = args[2]
        .parse()
        .context("length must be a positive integer")?;
    let op = args.get(3).map(String::as_str);

    let fd = open(
        path,
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {path}"))?;

    // Extend the file to `length` bytes before mapping: mmap does not resize files.
    // Any page beyond the file's actual size would generate SIGBUS on access.
    rustix::fs::ftruncate(fd.as_fd(), length as u64).context("ftruncate")?;

    // MAP_SHARED: stores to `slice` are written back to the file by the kernel's writeback.
    // PROT_READ | PROT_WRITE: both reads and writes via the pointer are allowed.
    // SAFETY: fd is valid; length > 0; offset 0; MAP_SHARED maps the real file.
    let addr = unsafe {
        mmap(
            std::ptr::null_mut(),
            length,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::SHARED,
            fd.as_fd(),
            0,
        )
        .context("mmap")?
    };

    println!("Mapped {length} bytes at {addr:p}");

    // The slice's lifetime must not outlive the mapping; it is dropped before munmap below.
    let slice = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), length) };

    match op {
        Some("r") => {
            // Reads trigger page faults that load data from the file's page cache.
            let preview: String = slice[..length.min(16)]
                .iter()
                .fold(String::new(), |mut s, b| {
                    use std::fmt::Write as _;
                    let _ = write!(s, "{b:02x} ");
                    s
                });
            println!("First bytes: {preview}");
        }
        Some("w") => {
            // With MAP_SHARED, these writes modify the file; inspect with `xxd` afterwards.
            slice.fill(b'Z');
            println!("Wrote 'Z' x {length} via mmap");
        }
        _ => {}
    }

    // munmap flushes any dirty MAP_SHARED pages back to the file before unmapping.
    // SAFETY: addr was returned by mmap with the same length.
    unsafe { munmap(addr, length).context("munmap")? };

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
