//! TLPI §47.4 — Monitor a `SysV` semaphore set (`svsem_mon`).
//!
//! `semctl(IPC_STAT)` fills a `semid_ds` with set-level metadata: permissions,
//! timestamps, and the semaphore count.  `semctl(GETVAL)` retrieves the current
//! value of each individual semaphore; `GETNCNT`/`GETZCNT` give the wait counts.
//!
//! Usage: `svsem_mon <semid>`
use anyhow::{Context, Result};

// Raw semctl command codes not exported by libc.
const GETVAL: libc::c_int = 12;
const GETNCNT: libc::c_int = 14;
const GETZCNT: libc::c_int = 15;

fn sem_stat(semid: libc::c_int) -> Result<libc::semid_ds> {
    let mut ds: libc::semid_ds = unsafe { std::mem::zeroed() };
    // SAFETY: IPC_STAT writes semid_ds; null check via return value.
    let rc = unsafe { libc::semctl(semid, 0, libc::IPC_STAT, &raw mut ds) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl IPC_STAT: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(ds)
}

fn sem_getval(semid: libc::c_int, semnum: libc::c_int) -> Result<libc::c_int> {
    // SAFETY: GETVAL requires only semid and semnum; no extra arg needed.
    let val = unsafe { libc::semctl(semid, semnum, GETVAL) };
    if val == -1 {
        return Err(anyhow::anyhow!(
            "semctl GETVAL({semnum}): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(val)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <semid>", args[0]);
    }
    let semid: libc::c_int = args[1].parse().context("semid")?;
    let ds = sem_stat(semid)?;
    let nsems = libc::c_int::try_from(ds.sem_nsems).unwrap_or(libc::c_int::MAX);

    println!("semid: {semid}  nsems: {nsems}");
    println!("sem_otime: {}  sem_ctime: {}", ds.sem_otime, ds.sem_ctime);

    for i in 0..nsems {
        let val = sem_getval(semid, i)?;
        // SAFETY: GETNCNT/GETZCNT require only semid and semnum.
        let ncnt = unsafe { libc::semctl(semid, i, GETNCNT) };
        let zcnt = unsafe { libc::semctl(semid, i, GETZCNT) };
        println!("  [{i}] value={val}  #waiting-for-nonzero={ncnt}  #waiting-for-zero={zcnt}");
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
    use super::{sem_getval, sem_stat};

    fn make_sem(n: libc::c_int) -> libc::c_int {
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, n, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_sem(id: libc::c_int) {
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_sem_stat_nsems() {
        let id = make_sem(2);
        let ds = sem_stat(id).expect("stat");
        assert_eq!(ds.sem_nsems, 2);
        remove_sem(id);
    }

    #[test]
    fn test_sem_getval_initial_zero() {
        let id = make_sem(1);
        assert_eq!(sem_getval(id, 0).expect("getval"), 0);
        remove_sem(id);
    }

    #[test]
    fn test_sem_stat_invalid_fails() {
        assert!(sem_stat(-1).is_err());
    }
}
