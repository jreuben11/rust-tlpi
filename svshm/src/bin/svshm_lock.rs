//! TLPI §48.5 — Lock `SysV` shared memory segments in RAM (`svshm_lock`).
//!
//! `shmctl(SHM_LOCK)` instructs the kernel to keep the segment's pages in
//! physical RAM — they will not be swapped out.  Requires `CAP_IPC_LOCK`.
//! Tagged `[C]` — a privileged operation.
//!
//! Usage: `svshm_lock <shmid>...`
use anyhow::Result;

fn shm_lock(shmid: libc::c_int) -> Result<()> {
    // SAFETY: SHM_LOCK with null buf is the correct call; requires CAP_IPC_LOCK.
    let rc = unsafe { libc::shmctl(shmid, libc::SHM_LOCK, std::ptr::null_mut()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "shmctl({shmid}, SHM_LOCK): {}",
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
        shm_lock(shmid)?;
        println!("Locked segment {shmid}");
        std::thread::sleep(std::time::Duration::from_secs(5));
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
    use super::shm_lock;

    #[test]
    fn test_shm_lock_invalid_fails() {
        assert!(shm_lock(-1).is_err());
    }
}
