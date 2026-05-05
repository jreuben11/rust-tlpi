//! TLPI §13.6 — `O_DIRECT` bypass of the kernel page cache.
//!
//! `O_DIRECT` instructs the kernel to transfer data directly between the
//! application buffer and the storage device, skipping the page cache entirely.
//! This is useful for applications (e.g. databases) that implement their own
//! caching and want to avoid double-buffering.
//!
//! **Alignment constraint**: both the buffer address and byte count must be
//! aligned to the device's logical block size (512 or 4096 bytes); misaligned
//! I/O returns `EINVAL`. We round up the requested byte count and allocate with
//! `std::alloc` to guarantee the required alignment.
//!
//! Key syscalls: `open(2)` with `O_DIRECT`, `read(2)`.
//! Usage: `direct_read file num-bytes`
use std::alloc::{Layout, alloc, dealloc};
use std::os::fd::AsFd as _;

use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use rustix::io::read;

const ALIGN: usize = 4096;

/// Round `num_bytes` up to the next multiple of `ALIGN` for `O_DIRECT` compliance.
const fn aligned_size(num_bytes: usize) -> usize {
    num_bytes.next_multiple_of(ALIGN)
}

/// Format the first `n` bytes of `buf` as space-separated hex (up to 32 bytes shown).
fn format_hex_preview(buf: &[u8], n: usize) -> String {
    buf[..n.min(32)].iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x} ");
        s
    })
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} file num-bytes", args[0]);

    let num: usize = args[2]
        .parse()
        .context("num-bytes must be a positive integer")?;
    // O_DIRECT requires the transfer length to be a multiple of the block size.
    let size = aligned_size(num);

    // Opening with `O_DIRECT` tells the kernel to bypass the page cache for all
    // I/O on this file descriptor.
    let fd = open(&args[1], OFlags::RDONLY | OFlags::DIRECT, Mode::empty())
        .with_context(|| format!("opening {} with O_DIRECT", args[1]))?;

    // `std::alloc::alloc` with `align=4096` guarantees the buffer starts on a
    // 4096-byte boundary — the minimum required by `O_DIRECT` on most devices.
    let layout = Layout::from_size_align(size, ALIGN).context("bad layout")?;
    // SAFETY: layout is valid and non-zero; we free with the same layout below.
    let buf_ptr = unsafe { alloc(layout) };
    anyhow::ensure!(!buf_ptr.is_null(), "allocation failed");

    let buf = unsafe { std::slice::from_raw_parts_mut(buf_ptr, size) };
    let n = read(fd.as_fd(), &mut *buf).context("read (O_DIRECT)")?;

    println!("Read {n} bytes via O_DIRECT");
    if n > 0 {
        println!("First bytes: {}", format_hex_preview(buf, n));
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

#[cfg(test)]
mod tests {
    use super::{ALIGN, aligned_size, format_hex_preview};

    #[test]
    fn test_aligned_size_already_aligned() {
        assert_eq!(aligned_size(4096), 4096);
        assert_eq!(aligned_size(8192), 8192);
    }

    #[test]
    fn test_aligned_size_rounds_up() {
        assert_eq!(aligned_size(1), ALIGN);
        assert_eq!(aligned_size(4095), ALIGN);
        assert_eq!(aligned_size(4097), 2 * ALIGN);
    }

    #[test]
    fn test_aligned_size_zero() {
        // next_multiple_of(n) on 0 returns 0 for nonzero n.
        assert_eq!(aligned_size(0), 0);
    }

    #[test]
    fn test_format_hex_preview_basic() {
        let s = format_hex_preview(&[0xde, 0xad, 0xbe, 0xef], 4);
        assert_eq!(s, "de ad be ef ");
    }

    #[test]
    fn test_format_hex_preview_truncates_at_32() {
        let data: Vec<u8> = (0u8..64).collect();
        let s = format_hex_preview(&data, 64);
        // Should only show 32 bytes (32 * 3 chars = 96 chars)
        assert_eq!(s.len(), 32 * 3);
        assert!(s.starts_with("00 01 02 "));
    }
}
