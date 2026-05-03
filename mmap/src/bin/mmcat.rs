/// TLPI §49.4 — `mmap` + `write` to stdout (cat via mmap).
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open, stat};
use rustix::io::write;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        let fd = open(path, OFlags::RDONLY, Mode::empty())
            .with_context(|| format!("opening {path}"))?;
        let st = stat(path).with_context(|| format!("stat({path})"))?;
        let len = usize::try_from(st.st_size).with_context(|| format!("file too large: {path}"))?;
        if len == 0 {
            continue;
        }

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

        let slice = unsafe { std::slice::from_raw_parts(addr.cast::<u8>(), len) };
        write(rustix::stdio::stdout(), slice).context("write")?;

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
