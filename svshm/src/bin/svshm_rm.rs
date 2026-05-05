//! TLPI §48.6 — Remove `SysV` shared memory segments (`svshm_rm`).
//!
//! `shmctl(IPC_RMID)` marks the segment for deletion.  If processes are
//! currently attached, the segment is not freed until the last `shmdt(2)`.
//! Tagged `[A]` — system-wide destructive operation.
//!
//! Usage: `svshm_rm <shmid>...`
use anyhow::Result;

fn remove_shm(shmid: libc::c_int) -> Result<()> {
    // SAFETY: IPC_RMID with null buf marks the segment for removal.
    let rc = unsafe { libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "shmctl({shmid}, IPC_RMID): {}",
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
        remove_shm(shmid)?;
        println!("Removed segment {shmid}");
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
    use super::remove_shm;

    #[test]
    #[ignore = "requires TLPI_ALLOW_DESTRUCTIVE=1; creates and destroys a real shm segment"]
    fn test_remove_shm_destroys_segment() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1"
        );
        let id = unsafe { libc::shmget(libc::IPC_PRIVATE, 4096, 0o600) };
        assert_ne!(id, -1);
        remove_shm(id).expect("remove");
        assert!(remove_shm(id).is_err());
    }

    #[test]
    fn test_remove_shm_invalid_fails() {
        assert!(remove_shm(-1).is_err());
    }
}
