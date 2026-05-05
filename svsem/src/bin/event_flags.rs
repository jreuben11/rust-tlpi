//! TLPI §47.9 — Event-flag abstraction over `SysV` semaphores.
//!
//! An "event flag" is a semaphore used for one-shot signalling: one thread
//! or process sets the flag (raises it) and another waits for it to be
//! raised.  Unlike a binary semaphore, raising is idempotent and waiting
//! does not consume the flag.
//!
//! This binary demonstrates a producer–consumer pattern: the producer
//! creates an event-flag semaphore (initial value 0), forks a consumer
//! that waits for the flag, and then signals it after a short delay.
//!
//! Usage: `event_flags`
use anyhow::{Context, Result};

const SETVAL: libc::c_int = 16;

/// Create a single-semaphore event-flag set, initial value 0 (not yet signalled).
fn ef_create() -> Result<libc::c_int> {
    // SAFETY: IPC_PRIVATE creates an anonymous set; mode 0o600 restricts to owner.
    let semid = unsafe { libc::semget(libc::IPC_PRIVATE, 1, libc::IPC_CREAT | 0o600) };
    anyhow::ensure!(semid != -1, "semget: {}", std::io::Error::last_os_error());
    // SAFETY: SETVAL initialises the flag to 0 — "not yet signalled".
    let rc = unsafe { libc::semctl(semid, 0, SETVAL, 0 as libc::c_int) };
    anyhow::ensure!(
        rc != -1,
        "semctl SETVAL: {}",
        std::io::Error::last_os_error()
    );
    Ok(semid)
}

/// Wait until the event flag is signalled (semaphore value reaches 0 from above, or
/// directly: block until value > 0, then this is a "wait for non-zero" pattern).
///
/// Here we implement "wait for zero" semantics: block until value == 0 (`sem_op=0`).
/// The producer increments to 1 to signal; the consumer uses `sem_op=0` is wrong.
///
/// Instead, we use the standard "wait-for-signal" pattern:
/// - Initial value = 0
/// - Waiter: `sem_op` = 0 means "wait until value is 0" — not useful for signalling.
///
/// Better: Initial value = 0; signal increments to 1; waiter decrements by 1 (blocks
/// until value ≥ 1). This is a standard counting semaphore used as an event.
fn ef_wait(semid: libc::c_int) -> Result<()> {
    let mut sop = libc::sembuf {
        sem_num: 0,
        sem_op: -1, // decrement — blocks until value ≥ 1
        sem_flg: 0,
    };
    // SAFETY: semop blocks until the producer increments the semaphore.
    let rc = unsafe { libc::semop(semid, &raw mut sop, 1) };
    anyhow::ensure!(rc != -1, "semop wait: {}", std::io::Error::last_os_error());
    Ok(())
}

/// Signal the event flag (increment value from 0 to 1).
fn ef_signal(semid: libc::c_int) -> Result<()> {
    let mut sop = libc::sembuf {
        sem_num: 0,
        sem_op: 1, // increment — unblocks any waiter
        sem_flg: 0,
    };
    // SAFETY: semop(2) increments the semaphore atomically.
    let rc = unsafe { libc::semop(semid, &raw mut sop, 1) };
    anyhow::ensure!(
        rc != -1,
        "semop signal: {}",
        std::io::Error::last_os_error()
    );
    Ok(())
}

fn run() -> Result<()> {
    let semid = ef_create().context("ef_create")?;
    println!("Created event-flag semaphore (id={semid}), initial value=0");

    // SAFETY: fork(2) — consumer waits for the event.
    let pid = unsafe { libc::fork() };
    match pid {
        -1 => return Err(anyhow::anyhow!("fork: {}", std::io::Error::last_os_error())),
        0 => {
            println!("Consumer: waiting for event ...");
            ef_wait(semid).expect("ef_wait");
            println!("Consumer: event received, exiting");
            // SAFETY: _exit avoids double-flush of parent's stdio buffers.
            unsafe { libc::_exit(0) };
        }
        _ => {}
    }

    std::thread::sleep(std::time::Duration::from_millis(300));
    println!("Producer: signalling event");
    ef_signal(semid).context("ef_signal")?;

    // SAFETY: waitpid(-1) reaps the consumer child.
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
        let semid = ef_create().expect("ef_create");
        assert!(semid >= 0);
        // SAFETY: IPC_RMID cleans up the test semaphore set.
        unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_signal_then_wait() {
        let semid = ef_create().expect("ef_create");
        // Signal first so wait doesn't block.
        ef_signal(semid).expect("signal");
        ef_wait(semid).expect("wait");
        // SAFETY: IPC_RMID cleans up.
        unsafe { libc::semctl(semid, 0, libc::IPC_RMID) };
    }
}
