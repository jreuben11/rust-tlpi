//! TLPI §48.3 — Monitor a `SysV` shared memory segment (`svshm_mon`).
//!
//! `shmctl(IPC_STAT)` fills a `shmid_ds` with the segment's permissions,
//! size, attach count, and access timestamps.
//!
//! Usage: `svshm_mon <shmid>`
use anyhow::{Context, Result};

fn shm_stat(shmid: libc::c_int) -> Result<libc::shmid_ds> {
    let mut ds: libc::shmid_ds = unsafe { std::mem::zeroed() };
    // SAFETY: IPC_STAT fills ds with current segment metadata.
    let rc = unsafe { libc::shmctl(shmid, libc::IPC_STAT, &raw mut ds) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "shmctl IPC_STAT: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(ds)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <shmid>", args[0]);
    }
    let shmid: libc::c_int = args[1].parse().context("shmid")?;
    let ds = shm_stat(shmid)?;

    println!("shmid:      {shmid}");
    println!("shm_segsz:  {}", ds.shm_segsz);
    println!("shm_nattch: {}", ds.shm_nattch);
    println!("shm_atime:  {}", ds.shm_atime);
    println!("shm_dtime:  {}", ds.shm_dtime);
    println!("shm_ctime:  {}", ds.shm_ctime);
    println!("shm_cpid:   {}", ds.shm_cpid);
    println!("shm_lpid:   {}", ds.shm_lpid);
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
    use super::shm_stat;

    fn make_shm(size: libc::size_t) -> libc::c_int {
        let id = unsafe { libc::shmget(libc::IPC_PRIVATE, size, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_shm(id: libc::c_int) {
        unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_shm_stat_size_matches() {
        let id = make_shm(8192);
        let ds = shm_stat(id).expect("stat");
        assert_eq!(ds.shm_segsz, 8192);
        assert_eq!(ds.shm_nattch, 0);
        remove_shm(id);
    }

    #[test]
    fn test_shm_stat_invalid_fails() {
        assert!(shm_stat(-1).is_err());
    }
}
