//! TLPI §54.2 — Create a POSIX shared memory object (`pshm_create`).
//!
//! `shm_open(3)` creates or opens a named shared memory object backed by
//! `tmpfs` (mounted at `/dev/shm` on Linux).  After creation the object has
//! zero size; `ftruncate(2)` sets the usable size.  `mmap(2)` maps it into
//! the process address space so it can be read and written like ordinary memory.
//!
//! Usage: `pshm_create [-cx] /shm-name size [octal-perms]`
//!   -c  O_CREAT   -x  O_EXCL   size in bytes   perms default 0o600
use anyhow::{Context, Result};
use rustix::fs::Mode;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use rustix::shm::OFlags;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut create = false;
    let mut excl = false;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-c" => create = true,
            "-x" => excl = true,
            _ => break,
        }
        i += 1;
    }
    if i + 1 >= args.len() {
        anyhow::bail!("Usage: {} [-cx] /shm-name size [octal-perms]", args[0]);
    }
    let name = &args[i];
    let size: usize = args[i + 1].parse().context("size")?;
    let perms = if args.len() > i + 2 {
        let oct: u32 = u32::from_str_radix(&args[i + 2], 8).context("octal-perms")?;
        Mode::from_bits_truncate(oct)
    } else {
        Mode::RUSR | Mode::WUSR
    };

    let mut flags = OFlags::RDWR;
    if create {
        flags |= OFlags::CREATE;
    }
    if excl {
        flags |= OFlags::EXCL;
    }

    let fd = rustix::shm::open(name.as_str(), flags, perms)
        .map_err(|e| anyhow::anyhow!("shm_open: {e}"))?;

    rustix::fs::ftruncate(&fd, size as u64).map_err(|e| anyhow::anyhow!("ftruncate: {e}"))?;

    if size > 0 {
        // SAFETY: fd is a valid shm fd; MAP_SHARED maps the whole object.
        let addr = unsafe {
            mmap(
                std::ptr::null_mut(),
                size,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::SHARED,
                &fd,
                0,
            )
        }
        .map_err(|e| anyhow::anyhow!("mmap: {e}"))?;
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
    use rustix::shm::OFlags;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-pshmcreate", std::process::id())
    }

    #[test]
    fn test_create_and_unlink() {
        let name = unique_name();
        let fd = rustix::shm::open(
            name.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            Mode::RUSR | Mode::WUSR,
        )
        .expect("shm_open");
        rustix::fs::ftruncate(&fd, 4096).expect("ftruncate");
        rustix::shm::unlink(name.as_str()).expect("unlink");
    }

    #[test]
    fn test_open_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(rustix::shm::open(name.as_str(), OFlags::RDWR, Mode::empty()).is_err());
    }
}
