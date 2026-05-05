//! TLPI §54.2 — Write a string into a POSIX shared memory object (`pshm_write`).
//!
//! Opens an existing shared memory object, resizes it to fit the string,
//! maps it with `mmap(2)`, copies the bytes in, then unmaps.  The data
//! persists in the shared memory object until overwritten or unlinked.
//!
//! Usage: `pshm_write /shm-name string`
use anyhow::Result;
use rustix::fs::Mode;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use rustix::shm::OFlags;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} /shm-name string", args[0]);
    }
    let name = &args[1];
    let data = args[2].as_bytes();
    let len = data.len();

    let fd = rustix::shm::open(name.as_str(), OFlags::RDWR, Mode::empty())
        .map_err(|e| anyhow::anyhow!("shm_open: {e}"))?;

    // Resize to fit the new string.
    rustix::fs::ftruncate(&fd, len as u64).map_err(|e| anyhow::anyhow!("ftruncate: {e}"))?;
    println!("Resized to {len} bytes");

    if len > 0 {
        // SAFETY: fd is a valid shm fd; PROT_WRITE | MAP_SHARED allows writing.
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
        .map_err(|e| anyhow::anyhow!("mmap: {e}"))?;

        println!("copying {len} bytes");
        // SAFETY: addr points to a valid MAP_SHARED mapping of `len` bytes.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), addr.cast::<u8>(), len) };

        // SAFETY: addr and len match the mmap call above.
        unsafe { munmap(addr, len) }.map_err(|e| anyhow::anyhow!("munmap: {e}"))?;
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
        format!("/tlpi-test-{}-pshmwrite", std::process::id())
    }

    #[test]
    fn test_write_and_read_back() {
        let name = unique_name();
        let msg = b"hello pshm";
        let len = msg.len();

        // Create the shm object.
        let fd = rustix::shm::open(
            name.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            Mode::RUSR | Mode::WUSR,
        )
        .expect("create");
        rustix::fs::ftruncate(&fd, len as u64).expect("ftruncate");
        // SAFETY: valid fd, size, and flags.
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
        .expect("mmap write");
        // SAFETY: addr is valid for len bytes.
        unsafe { std::ptr::copy_nonoverlapping(msg.as_ptr(), addr.cast::<u8>(), len) };
        // SAFETY: addr/len match.
        unsafe { munmap(addr, len) }.expect("munmap write");

        // Read back.
        let fd2 = rustix::shm::open(name.as_str(), OFlags::RDONLY, Mode::empty()).expect("reopen");
        // SAFETY: valid fd, read-only map.
        let addr2 = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                ProtFlags::READ,
                MapFlags::SHARED,
                &fd2,
                0,
            )
        }
        .expect("mmap read");
        let mut buf = vec![0u8; len];
        // SAFETY: addr2 is valid for len bytes.
        unsafe { std::ptr::copy_nonoverlapping(addr2.cast::<u8>(), buf.as_mut_ptr(), len) };
        // SAFETY: addr2/len match.
        unsafe { munmap(addr2, len) }.expect("munmap read");
        rustix::shm::unlink(name.as_str()).expect("unlink");
        assert_eq!(buf, msg);
    }
}
