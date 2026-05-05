//! TLPI §47.7 — Demonstrate `SysV` semaphore mutual exclusion (`svsem_demo`).
//!
//! Creates a binary semaphore (nsems=1, initial value=1) and forks `nchildren`
//! child processes.  Each child loops `nloops` times, acquiring the semaphore
//! (decrement to 0), printing its PID, sleeping briefly, then releasing it
//! (increment to 1).  The semaphore ensures only one child is in the critical
//! section at a time.
//!
//! Usage: `svsem_demo <nchildren> <nloops>`
use anyhow::{Context, Result};

const SETVAL: libc::c_int = 16;

fn semop1(semid: libc::c_int, op: libc::c_short, flags: libc::c_short) -> Result<()> {
    let mut sop = libc::sembuf {
        sem_num: 0,
        sem_op: op,
        sem_flg: flags,
    };
    // SAFETY: sop is a valid sembuf; semop(2) is called with nsops=1.
    let rc = unsafe { libc::semop(semid, &raw mut sop, 1) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semop: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} <nchildren> <nloops>", args[0]);
    }
    let nchildren: u32 = args[1].parse().context("nchildren")?;
    let nloops: u32 = args[2].parse().context("nloops")?;

    // SAFETY: semget with IPC_PRIVATE creates an anonymous set.
    let semid = unsafe { libc::semget(libc::IPC_PRIVATE, 1, libc::IPC_CREAT | 0o600) };
    if semid == -1 {
        return Err(anyhow::anyhow!(
            "semget: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: SETVAL initialises the semaphore to 1 (binary semaphore).
    unsafe { libc::semctl(semid, 0, SETVAL, 1 as libc::c_int) };

    for child_num in 0..nchildren {
        // SAFETY: fork(2) — child diverges from parent here.
        let pid = unsafe { libc::fork() };
        match pid {
            -1 => return Err(anyhow::anyhow!("fork: {}", std::io::Error::last_os_error())),
            0 => {
                for _ in 0..nloops {
                    semop1(semid, -1, 0).expect("acquire");
                    println!("[child {child_num} pid={}] in critical section", unsafe {
                        libc::getpid()
                    });
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    semop1(semid, 1, 0).expect("release");
                }
                // SAFETY: _exit avoids double-flush of parent stdio buffers.
                unsafe { libc::_exit(0) };
            }
            _ => {}
        }
    }

    // Wait for all children.
    for _ in 0..nchildren {
        // SAFETY: waitpid(-1, ...) reaps any child.
        unsafe { libc::waitpid(-1, std::ptr::null_mut(), 0) };
    }

    // SAFETY: IPC_RMID removes the semaphore set.
    unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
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
    use super::semop1;

    fn make_binary_sem() -> libc::c_int {
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, 1, 0o600) };
        assert_ne!(id, -1);
        unsafe {
            libc::semctl(id, 0, 16 /* SETVAL */, 1 as libc::c_int)
        };
        id
    }

    fn remove_sem(id: libc::c_int) {
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_semop1_acquire_release() {
        let id = make_binary_sem();
        let nowait = libc::c_short::try_from(libc::IPC_NOWAIT).expect("IPC_NOWAIT fits i16");
        semop1(id, -1, nowait).expect("acquire");
        semop1(id, 1, 0).expect("release");
        remove_sem(id);
    }

    #[test]
    fn test_semop1_acquire_twice_nowait_fails() {
        let id = make_binary_sem();
        let nowait = libc::c_short::try_from(libc::IPC_NOWAIT).expect("IPC_NOWAIT fits i16");
        semop1(id, -1, nowait).expect("first acquire");
        // Semaphore is now 0; second acquire with NOWAIT must fail.
        assert!(semop1(id, -1, nowait).is_err());
        remove_sem(id);
    }
}
