//! TLPI §47.6 — Remove `SysV` semaphore sets (`svsem_rm`).
//!
//! `semctl(IPC_RMID)` destroys the set immediately; all blocked `semop(2)`
//! callers are woken with `EINVAL`.  Tagged `[A]` — requires
//! `TLPI_ALLOW_DESTRUCTIVE=1` for the unit test.
//!
//! Usage: `svsem_rm <semid>...`
use anyhow::Result;

fn remove_sem(semid: libc::c_int) -> Result<()> {
    // SAFETY: IPC_RMID with semnum=0 destroys the entire set.
    let rc = unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl({semid}, IPC_RMID): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        anyhow::bail!("Usage: {} <semid>...", args[0]);
    }
    for arg in &args[1..] {
        let semid: libc::c_int = arg
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid semid: {arg}"))?;
        remove_sem(semid)?;
        println!("Removed semaphore set {semid}");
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
    use super::remove_sem;

    #[test]
    #[ignore = "requires TLPI_ALLOW_DESTRUCTIVE=1; creates and destroys a real semaphore set"]
    fn test_remove_sem_destroys_set() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1"
        );
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, 1, 0o600) };
        assert_ne!(id, -1);
        remove_sem(id).expect("remove");
        assert!(remove_sem(id).is_err());
    }

    #[test]
    fn test_remove_sem_invalid_fails() {
        assert!(remove_sem(-1).is_err());
    }
}
