//! TLPI §47.8 — Race-free `SysV` semaphore initialization (`svsem_good_init`).
//!
//! The classic race with `SysV` semaphores: `semget(IPC_CREAT)` and
//! `semctl(SETVAL/SETALL)` are separate syscalls.  Between them, another
//! process may observe the uninitialised (zero) values.
//!
//! The safe pattern is to use `IPC_CREAT | IPC_EXCL` so exactly one process
//! wins creation; that process initialises the semaphore and then checks
//! `sem_otime == 0` to confirm it was the initialiser.  Other processes poll
//! `IPC_STAT` until `sem_otime != 0`, which signals completed initialization.
//!
//! Usage: `svsem_good_init <key>`
use anyhow::{Context, Result};

const SETVAL: libc::c_int = 16;

fn initialize_sem(semid: libc::c_int, initial_val: libc::c_int) -> Result<()> {
    // SAFETY: SETVAL sets the value of semaphore 0.
    let rc = unsafe { libc::semctl(semid, 0, SETVAL, initial_val) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl SETVAL: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn wait_for_init(semid: libc::c_int) -> Result<()> {
    // Poll sem_otime: once it's non-zero the initialiser has run semop/semctl.
    loop {
        let mut ds: libc::semid_ds = unsafe { std::mem::zeroed() };
        // SAFETY: IPC_STAT fills ds.
        let rc = unsafe { libc::semctl(semid, 0, libc::IPC_STAT, &raw mut ds) };
        if rc == -1 {
            return Err(anyhow::anyhow!(
                "semctl IPC_STAT: {}",
                std::io::Error::last_os_error()
            ));
        }
        if ds.sem_otime != 0 {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <key>", args[0]);
    }
    let key: libc::key_t = args[1].parse().context("key")?;

    // SAFETY: semget — try exclusive creation first.
    let semid = unsafe { libc::semget(key, 1, libc::IPC_CREAT | libc::IPC_EXCL | 0o600) };

    if semid == -1 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::EEXIST) {
            return Err(anyhow::anyhow!("semget: {err}"));
        }
        // SAFETY: semget without flags retrieves existing set by key.
        let semid = unsafe { libc::semget(key, 1, 0o600) };
        if semid == -1 {
            return Err(anyhow::anyhow!(
                "semget existing: {}",
                std::io::Error::last_os_error()
            ));
        }
        println!("Semaphore {semid} already exists; waiting for initialization...");
        wait_for_init(semid)?;
        println!("Semaphore ready");
    } else {
        println!("Created semaphore {semid}; initializing...");
        initialize_sem(semid, 1)?;
        // A semop with +0 (no-op) updates sem_otime, signalling to waiters.
        let mut sop = libc::sembuf {
            sem_num: 0,
            sem_op: 0,
            sem_flg: 0,
        };
        // SAFETY: semop with 0 op is a no-op but updates sem_otime.
        unsafe { libc::semop(semid, &raw mut sop, 1) };
        println!("Semaphore initialized");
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
    use super::{initialize_sem, wait_for_init};

    fn make_sem() -> libc::c_int {
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, 1, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_sem(id: libc::c_int) {
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_initialize_sem_sets_value() {
        let id = make_sem();
        initialize_sem(id, 3).expect("init");
        let val = unsafe {
            libc::semctl(id, 0, 12 /* GETVAL */)
        };
        assert_eq!(val, 3);
        remove_sem(id);
    }

    #[test]
    fn test_wait_for_init_already_initialised() {
        let id = make_sem();
        // Set sem_otime by running a semop.
        let mut sop = libc::sembuf {
            sem_num: 0,
            sem_op: 0,
            sem_flg: 0,
        };
        unsafe { libc::semop(id, &raw mut sop, 1) };
        wait_for_init(id).expect("wait");
        remove_sem(id);
    }
}
