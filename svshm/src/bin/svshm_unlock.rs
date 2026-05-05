//! TLPI §48.5 — Unlock `SysV` shared memory segments (`svshm_unlock`).
//!
//! `shmctl(SHM_UNLOCK)` reverses a previous `SHM_LOCK`: the kernel may once
//! again swap the segment's pages to disk.
//!
//! Usage: `svshm_unlock <shmid>...`
use anyhow::Result;

fn shm_unlock(shmid: libc::c_int) -> Result<()> {
    // SAFETY: SHM_UNLOCK with null buf is the correct call.
    let rc = unsafe { libc::shmctl(shmid, libc::SHM_UNLOCK, std::ptr::null_mut()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "shmctl({shmid}, SHM_UNLOCK): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        anyhow::bail!("Usage: {} <shmid>...", args[0]);
    }
    for arg in &args[1..] {
        let shmid: libc::c_int = arg
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid shmid: {arg}"))?;
        shm_unlock(shmid)?;
        println!("Unlocked segment {shmid}");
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
    use super::shm_unlock;

    #[test]
    fn test_shm_unlock_invalid_fails() {
        assert!(shm_unlock(-1).is_err());
    }
}
