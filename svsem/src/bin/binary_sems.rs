//! TLPI §47.8 — Binary semaphore abstraction over `SysV` semaphore sets.
//!
//! Wraps a `SysV` semaphore set as a collection of binary (0/1) semaphores.
//! Each semaphore can be either *reserved* (value 0) or *released* (value 1).
//! Operations use `SEM_UNDO` so the kernel reverses them if the holder dies.
//!
//! This binary demonstrates: create a set, reserve/release semaphore 0,
//! fork a child that tries to reserve the same semaphore, release from
//! the parent, and observe the child unblocking.
//!
//! Usage: `binary_sems`
use anyhow::{Context, Result};

const SETVAL: libc::c_int = 16;
#[allow(clippy::cast_possible_truncation)]
const SEM_UNDO_FLAG: libc::c_short = libc::SEM_UNDO as libc::c_short;

fn semop1(semid: libc::c_int, semnum: u16, op: libc::c_short) -> Result<()> {
    let mut sop = libc::sembuf {
        sem_num: semnum,
        sem_op: op,
        sem_flg: SEM_UNDO_FLAG,
    };
    // SAFETY: sop is a valid sembuf; semop(2) blocks until the operation can proceed.
    let rc = unsafe { libc::semop(semid, &raw mut sop, 1) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semop: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// Reserve (acquire) semaphore `semnum` — blocks if already 0.
fn bs_reserve(semid: libc::c_int, semnum: u16) -> Result<()> {
    semop1(semid, semnum, -1)
}

/// Release semaphore `semnum` — increments value back to 1.
fn bs_release(semid: libc::c_int, semnum: u16) -> Result<()> {
    semop1(semid, semnum, 1)
}

/// Create a semaphore set with `nsems` binary semaphores, all initialized to 1.
fn bs_create(nsems: libc::c_int) -> Result<libc::c_int> {
    // SAFETY: IPC_PRIVATE creates an anonymous set; mode 0o600 restricts to owner.
    let semid = unsafe { libc::semget(libc::IPC_PRIVATE, nsems, libc::IPC_CREAT | 0o600) };
    anyhow::ensure!(semid != -1, "semget: {}", std::io::Error::last_os_error());
    for i in 0..nsems {
        // SAFETY: SETVAL initializes semaphore i to 1 (released state).
        let rc = unsafe { libc::semctl(semid, i, SETVAL, 1 as libc::c_int) };
        anyhow::ensure!(
            rc != -1,
            "semctl SETVAL: {}",
            std::io::Error::last_os_error()
        );
    }
    Ok(semid)
}

fn run() -> Result<()> {
    let semid = bs_create(1).context("bs_create")?;
    println!("Created semaphore set (id={semid}), initial value=1");

    // Reserve (acquire) the semaphore in the parent.
    bs_reserve(semid, 0).context("bs_reserve")?;
    println!("Parent: reserved semaphore 0 (value now 0)");

    // SAFETY: fork(2) — child will block on bs_reserve below.
    let pid = unsafe { libc::fork() };
    match pid {
        -1 => return Err(anyhow::anyhow!("fork: {}", std::io::Error::last_os_error())),
        0 => {
            println!("Child: waiting to reserve semaphore 0 ...");
            bs_reserve(semid, 0).expect("child bs_reserve");
            println!("Child: got semaphore 0");
            bs_release(semid, 0).expect("child bs_release");
            println!("Child: released semaphore 0, exiting");
            // SAFETY: _exit avoids double-flush of parent's stdio buffers.
            unsafe { libc::_exit(0) };
        }
        _ => {}
    }

    std::thread::sleep(std::time::Duration::from_millis(200));
    println!("Parent: releasing semaphore 0 (child will unblock)");
    bs_release(semid, 0).context("bs_release")?;

    // SAFETY: waitpid(-1) reaps the child.
    unsafe { libc::waitpid(-1, std::ptr::null_mut(), 0) };

    // SAFETY: IPC_RMID removes the semaphore set.
    unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    println!("Semaphore set removed");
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
    use super::*;

    #[test]
    fn test_create_and_destroy() {
        let semid = bs_create(2).expect("bs_create");
        assert!(semid >= 0);
        // SAFETY: IPC_RMID removes the test semaphore set.
        unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_reserve_release() {
        let semid = bs_create(1).expect("bs_create");
        bs_reserve(semid, 0).expect("reserve");
        bs_release(semid, 0).expect("release");
        // SAFETY: cleanup.
        unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    }
}
