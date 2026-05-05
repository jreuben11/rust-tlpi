//! TLPI §54.2 — Unlink a POSIX shared memory object (`pshm_unlink`).
//!
//! `shm_unlink(3)` removes the named shared memory object from the filesystem
//! namespace.  Like `unlink(2)` for regular files, existing mappings continue
//! to work until unmapped; the memory is released when the last mapping is
//! destroyed.
//!
//! Usage: `pshm_unlink /shm-name`
use anyhow::Result;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} /shm-name", args[0]);
    }
    rustix::shm::unlink(args[1].as_str()).map_err(|e| anyhow::anyhow!("shm_unlink: {e}"))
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
        format!("/tlpi-test-{}-pshmunlink", std::process::id())
    }

    #[test]
    fn test_unlink_existing() {
        let name = unique_name();
        rustix::shm::open(
            name.as_str(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            Mode::RUSR | Mode::WUSR,
        )
        .expect("create");
        rustix::shm::unlink(name.as_str()).expect("unlink");
    }

    #[test]
    fn test_unlink_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(rustix::shm::unlink(name.as_str()).is_err());
    }
}
