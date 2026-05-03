/// TLPI §13.6 — `O_DIRECT` bypass of the page cache.
///
/// `O_DIRECT` requires buffer alignment to the block size (512 or 4096 bytes).
/// We use `rustix` to open with `O_DIRECT` and allocate an aligned buffer.
///
/// Usage: `direct_read` file num-bytes
use std::alloc::{Layout, alloc, dealloc};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::read;

const ALIGN: usize = 4096;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file num-bytes", args[0]);

    let num: usize = args[2].parse().context("num-bytes must be a positive integer")?;
    // Round up to alignment boundary.
    let size = num.next_multiple_of(ALIGN);

    let fd = open(&args[1], OFlags::RDONLY | OFlags::DIRECT, Mode::empty())
        .with_context(|| format!("opening {} with O_DIRECT", args[1]))?;

    let layout = Layout::from_size_align(size, ALIGN).context("bad layout")?;
    // SAFETY: layout is valid and non-zero; we free with the same layout below.
    let buf_ptr = unsafe { alloc(layout) };
    anyhow::ensure!(!buf_ptr.is_null(), "allocation failed");

    let buf = unsafe { std::slice::from_raw_parts_mut(buf_ptr, size) };
    let n = read(fd.as_fd(), &mut *buf).context("read (O_DIRECT)")?;

    println!("Read {n} bytes via O_DIRECT");
    if n > 0 {
        let hex: String = buf[..n.min(32)]
            .iter()
            .fold(String::new(), |mut s, b| {
                use std::fmt::Write as _;
                let _ = write!(s, "{b:02x} ");
                s
            });
        println!("First bytes: {hex}");
    }

    // SAFETY: ptr was allocated with this layout above.
    unsafe { dealloc(buf_ptr, layout) };

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
