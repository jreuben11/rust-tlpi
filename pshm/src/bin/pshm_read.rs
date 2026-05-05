//! TLPI §54.2 — Read contents of a POSIX shared memory object (`pshm_read`).
//!
//! Opens an existing shared memory object read-only, determines its current
//! size via `fstat(2)`, maps it with `PROT_READ | MAP_SHARED`, writes the
//! bytes to stdout, then unmaps.  The size comes from `stat.st_size` since
//! the writer set it via `ftruncate(2)`.
//!
//! Usage: `pshm_read /shm-name`
use std::io::Write;

use anyhow::Result;
use rustix::fs::Mode;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use rustix::shm::OFlags;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /shm-name", args[0]);
    }
    let name = &args[1];

    let fd = rustix::shm::open(name.as_str(), OFlags::RDONLY, Mode::empty())
        .map_err(|e| anyhow::anyhow!("shm_open: {e}"))?;

    // fstat gives us the current object size set by ftruncate.
    let stat = rustix::fs::fstat(&fd).map_err(|e| anyhow::anyhow!("fstat: {e}"))?;
    let size = usize::try_from(stat.st_size).expect("st_size fits usize");

    if size > 0 {
        // SAFETY: fd is a valid shm fd opened RDONLY; PROT_READ | MAP_SHARED is safe.
        let addr = unsafe {
            mmap(
                std::ptr::null_mut(),
                size,
                ProtFlags::READ,
                MapFlags::SHARED,
                &fd,
                0,
            )
        }
        .map_err(|e| anyhow::anyhow!("mmap: {e}"))?;

        // SAFETY: addr is a valid mapping of exactly `size` bytes.
        let slice = unsafe { std::slice::from_raw_parts(addr.cast::<u8>(), size) };
        std::io::stdout().write_all(slice)?;
        println!();

        // SAFETY: addr and size match the mmap call above.
        unsafe { munmap(addr, size) }.map_err(|e| anyhow::anyhow!("munmap: {e}"))?;
    }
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
    use rustix::fs::Mode;
    use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
    use rustix::shm::OFlags;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pshmread", std::process::id())
    }

    #[test]
    fn test_read_returns_written_data() {
        let name = unique_name();
        let data = b"pshm read test";
        let len = data.len();

        let fd = rustix::shm::open(
            name.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            Mode::RUSR | Mode::WUSR,
        )
        .expect("create");
        rustix::fs::ftruncate(&fd, len as u64).expect("ftruncate");
        // SAFETY: valid fd, writable map.
        let addr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::SHARED,
                &fd,
                0,
            )
        }
        .expect("mmap");
        // SAFETY: addr is valid for len bytes.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), addr.cast::<u8>(), len) };
        // SAFETY: addr/len match.
        unsafe { munmap(addr, len) }.expect("munmap");
        drop(fd);

        // Re-open read-only and verify.
        let fd2 = rustix::shm::open(name.as_str(), OFlags::RDONLY, Mode::empty()).expect("reopen");
        let stat = rustix::fs::fstat(&fd2).expect("fstat");
        let size = stat.st_size as usize;
        assert_eq!(size, len);
        // SAFETY: valid read-only map.
        let addr2 = unsafe {
            mmap(
                std::ptr::null_mut(),
                size,
                ProtFlags::READ,
                MapFlags::SHARED,
                &fd2,
                0,
            )
        }
        .expect("mmap2");
        let mut buf = vec![0u8; size];
        // SAFETY: addr2 valid for size bytes.
        unsafe { std::ptr::copy_nonoverlapping(addr2.cast::<u8>(), buf.as_mut_ptr(), size) };
        // SAFETY: addr2/size match.
        unsafe { munmap(addr2, size) }.expect("munmap2");
        rustix::shm::unlink(name.as_str()).expect("unlink");
        assert_eq!(buf, data);
    }
}
