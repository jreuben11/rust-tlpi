//! TLPI §49 (supplement) — Non-linear mapping via `remap_file_pages(2)`.
//!
//! Creates a 3-page temp file filled with 'a', 'b', 'c' pages, maps it
//! `MAP_SHARED`, then swaps the virtual page order to 2-1-0 so that address 0
//! shows file page 2 ('c') and address 2*PAGE shows file page 0 ('a'). The
//! rearrangement is pure kernel page-table manipulation — no data is copied.
//! Note: `remap_file_pages(2)` is soft-deprecated since Linux 3.16 (replaced
//! by overlapping `mmap()` calls with different offsets) but still functional.
//!
//! Usage: `t_remap_file_pages [file]`
use std::io::Write as _;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let path: PathBuf = std::env::args().nth(1).map_or_else(
        || std::env::temp_dir().join("t_remap_file_pages.tmp"),
        PathBuf::from,
    );

    let page_size_raw = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    anyhow::ensure!(page_size_raw > 0, "sysconf(_SC_PAGESIZE) failed");
    let page_size = usize::try_from(page_size_raw).context("page_size overflow")?;

    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;

    // Write three pages: 'a' × page_size, 'b' × page_size, 'c' × page_size.
    for &ch in b"abc" {
        file.write_all(&vec![ch; page_size]).context("write page")?;
    }
    file.flush()?;

    let len = 3 * page_size;
    let fd = {
        use std::os::unix::io::AsRawFd;
        file.as_raw_fd()
    };

    // MAP_SHARED so remap_file_pages writes back to the temp file.
    let addr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    anyhow::ensure!(addr != libc::MAP_FAILED, "mmap failed");

    println!("Mapped at {addr:p}");
    println!(
        "Before remap: byte[0]={} byte[page]={} byte[2*page]={}",
        unsafe { *addr.cast::<u8>() } as char,
        unsafe { *addr.add(page_size).cast::<u8>() } as char,
        unsafe { *addr.add(2 * page_size).cast::<u8>() } as char,
    );

    // Remap so virtual order becomes: page-2, page-1, page-0.
    // remap_file_pages(addr, size, prot=0, pgoff, flags=0): addr+0 → file page 2
    let rc = unsafe { libc::remap_file_pages(addr, page_size, 0, 2, 0) };
    if rc != 0 {
        bail!(
            "remap_file_pages(0→2) failed: {}",
            std::io::Error::last_os_error()
        );
    }
    // addr+2*page → file page 0
    let rc = unsafe { libc::remap_file_pages(addr.add(2 * page_size), page_size, 0, 0, 0) };
    if rc != 0 {
        bail!(
            "remap_file_pages(2→0) failed: {}",
            std::io::Error::last_os_error()
        );
    }

    println!(
        "After  remap: byte[0]={} byte[page]={} byte[2*page]={}",
        unsafe { *addr.cast::<u8>() } as char,
        unsafe { *addr.add(page_size).cast::<u8>() } as char,
        unsafe { *addr.add(2 * page_size).cast::<u8>() } as char,
    );

    unsafe { libc::munmap(addr, len) };
    let _ = std::fs::remove_file(&path);
    Ok(())
}
