//! TLPI §48.7 — Transfer data through `SysV` shared memory (reader side).
//!
//! The reader looks up the shared memory and semaphore set created by the
//! writer, attaches read-only, then loops: waits for `READ_SEM`, copies the
//! block to stdout, releases `WRITE_SEM`.  A `cnt == 0` block signals EOF.
//!
//! Run after `svshm_xfr_writer`: `svshm_xfr_reader > outfile`
//!
//! Usage: `svshm_xfr_reader`
use std::io::Write;

use anyhow::Result;

const SEM_KEY: libc::key_t = 0x5678;
const SHM_KEY: libc::key_t = 0x1234;
const BUF_SIZE: usize = 1024;
const WRITE_SEM: libc::c_int = 0;
const READ_SEM: libc::c_int = 1;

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
    // SAFETY: sop is a valid sembuf.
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
    // Look up existing semaphore set created by the writer.
    // SAFETY: semget flags=0 retrieves the existing set by key.
    let semid = unsafe { libc::semget(SEM_KEY, 0, 0) };
    if semid == -1 {
        return Err(anyhow::anyhow!(
            "semget: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Look up existing shared memory segment.
    // SAFETY: shmget flags=0 retrieves the existing segment by key.
    let shm_id = unsafe { libc::shmget(SHM_KEY, 0, 0) };
    if shm_id == -1 {
        return Err(anyhow::anyhow!(
            "shmget: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Attach read-only — reader never writes.
    // SAFETY: SHM_RDONLY maps the segment read-only.
    let shmp = unsafe { libc::shmat(shm_id, std::ptr::null(), libc::SHM_RDONLY) };
    if shmp as isize == -1 {
        return Err(anyhow::anyhow!(
            "shmat: {}",
            std::io::Error::last_os_error()
        ));
    }
    let seg = shmp.cast::<ShmSeg>();

    let mut xfrs = 0u64;
    let mut bytes = 0u64;
    let mut stdout = std::io::stdout();

    loop {
        reserve(semid, READ_SEM)?;

        // SAFETY: seg is read-only; cnt and buf are valid after WRITE_SEM released.
        let cnt = usize::try_from(unsafe { (*seg).cnt }).expect("cnt >= 0");
        if cnt == 0 {
            break;
        }

        let buf = unsafe { &(&(*seg).buf)[..cnt] };
        stdout.write_all(buf)?;
        bytes += u64::try_from(cnt).expect("cnt fits u64");
        xfrs += 1;

        release(semid, WRITE_SEM)?;
    }

    // SAFETY: shmdt removes the read-only mapping.
    unsafe { libc::shmdt(shmp) };

    // Give writer one more turn so it can clean up.
    release(semid, WRITE_SEM)?;

    eprintln!("Received {bytes} bytes in {xfrs} transfers");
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
    // Integration test — requires svshm_xfr_writer running concurrently.
    // Covered by manual end-to-end testing.
}
