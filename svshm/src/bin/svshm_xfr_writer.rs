//! TLPI §48.7 — Transfer data through `SysV` shared memory (writer side).
//!
//! The writer creates a shared memory segment and a two-semaphore set to
//! coordinate lock-step access with the reader.  Semaphore 0 (`WRITE_SEM`)
//! controls writer access; semaphore 1 (`READ_SEM`) controls reader access.
//! The writer reads blocks from stdin into the shared segment, signals the
//! reader after each block, then waits for the reader to signal back.
//! A `cnt == 0` block signals EOF.
//!
//! Run first: `svshm_xfr_writer < infile &`; then `svshm_xfr_reader > outfile`.
//!
//! Usage: `svshm_xfr_writer`
use std::io::Read;

use anyhow::Result;

const SHM_KEY: libc::key_t = 0x1234;
const SEM_KEY: libc::key_t = 0x5678;
const OBJ_PERMS: libc::c_int = 0o660;
const BUF_SIZE: usize = 1024;
const WRITE_SEM: libc::c_int = 0;
const READ_SEM: libc::c_int = 1;
const SETVAL: libc::c_int = 16;

#[repr(C)]
struct ShmSeg {
    cnt: libc::c_int,
    buf: [u8; BUF_SIZE],
}

fn sem_op(semid: libc::c_int, semnum: libc::c_int, op: libc::c_short) -> Result<()> {
    // semnum is always 0 or 1; cast is safe.
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let mut sop = libc::sembuf {
        sem_num: semnum as libc::c_ushort,
        sem_op: op,
        sem_flg: 0,
    };
    // SAFETY: sop is valid; semop(2) atomically applies the operation.
    let rc = unsafe { libc::semop(semid, &raw mut sop, 1) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semop: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn reserve(semid: libc::c_int, sem: libc::c_int) -> Result<()> {
    sem_op(semid, sem, -1)
}

fn release(semid: libc::c_int, sem: libc::c_int) -> Result<()> {
    sem_op(semid, sem, 1)
}

fn run() -> Result<()> {
    // Create semaphore set: writer starts with access (WRITE_SEM=1), reader waits (READ_SEM=0).
    // SAFETY: semget(IPC_CREAT) creates a new two-semaphore set.
    let semid = unsafe { libc::semget(SEM_KEY, 2, libc::IPC_CREAT | OBJ_PERMS) };
    if semid == -1 {
        return Err(anyhow::anyhow!(
            "semget: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: SETVAL initialises each semaphore individually.
    unsafe { libc::semctl(semid, WRITE_SEM, SETVAL, 1 as libc::c_int) };
    unsafe { libc::semctl(semid, READ_SEM, SETVAL, 0 as libc::c_int) };

    // Create shared memory segment.
    // SAFETY: shmget(IPC_CREAT) creates a new segment of sizeof(ShmSeg) bytes.
    let shm_id = unsafe {
        libc::shmget(
            SHM_KEY,
            std::mem::size_of::<ShmSeg>(),
            libc::IPC_CREAT | OBJ_PERMS,
        )
    };
    if shm_id == -1 {
        return Err(anyhow::anyhow!(
            "shmget: {}",
            std::io::Error::last_os_error()
        ));
    }

    // SAFETY: shmat with null addr, flags=0 (read-write).
    let shmp = unsafe { libc::shmat(shm_id, std::ptr::null(), 0) };
    if shmp as isize == -1 {
        return Err(anyhow::anyhow!(
            "shmat: {}",
            std::io::Error::last_os_error()
        ));
    }
    let seg = shmp.cast::<ShmSeg>();

    let mut xfrs = 0u64;
    let mut bytes = 0u64;
    let mut stdin = std::io::stdin();

    loop {
        reserve(semid, WRITE_SEM)?;

        // SAFETY: seg points into a valid mapped ShmSeg; we write cnt then buf.
        let n = {
            let buf = unsafe { &mut (*seg).buf };
            stdin.read(buf).unwrap_or(0)
        };
        unsafe { (*seg).cnt = libc::c_int::try_from(n).unwrap_or(0) };

        release(semid, READ_SEM)?;

        if n == 0 {
            break;
        }
        xfrs += 1;
        bytes += n as u64;
    }

    // SAFETY: shmdt removes the mapping from this process.
    unsafe { libc::shmdt(shmp) };
    eprintln!("Sent {bytes} bytes in {xfrs} transfers");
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
    // Integration test — requires svshm_xfr_reader running concurrently.
    // Covered by manual end-to-end testing.
}
