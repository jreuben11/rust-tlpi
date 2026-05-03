/// TLPI §49.2 — `mmap(2)`, `MAP_SHARED`/`MAP_PRIVATE`, read/write.
///
/// Usage: `t_mmap` file length [{r|w}]
///   Opens file, maps `length` bytes, optionally reads or writes via the mapping.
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

    // Ensure file is at least `length` bytes.
    rustix::fs::ftruncate(fd.as_fd(), length as u64).context("ftruncate")?;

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

    let slice = unsafe { std::slice::from_raw_parts_mut(addr.cast::<u8>(), length) };

    match op {
        Some("r") => {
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
            slice.fill(b'Z');
            println!("Wrote 'Z' x {length} via mmap");
        }
        _ => {}
    }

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
