//! TLPI §48.2 — Attach and detach a `SysV` shared memory segment (`svshm_attach`).
//!
//! `shmat(2)` maps the segment into the process's virtual address space.
//! The kernel chooses the address when `shmaddr` is NULL.
//! `shmdt(2)` removes the mapping; the segment itself persists until
//! `shmctl(IPC_RMID)` is called.
//!
//! Usage: `svshm_attach <shmid>`
use anyhow::{Context, Result};

fn shm_attach(shmid: libc::c_int) -> Result<*mut libc::c_void> {
    // SAFETY: shmat with null addr lets the kernel choose the mapping address;
    // flags=0 means read-write.
    let addr = unsafe { libc::shmat(shmid, std::ptr::null(), 0) };
    if addr as isize == -1 {
        return Err(anyhow::anyhow!(
            "shmat: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(addr)
}

fn shm_detach(addr: *mut libc::c_void) -> Result<()> {
    // SAFETY: addr was returned by a successful shmat call.
    let rc = unsafe { libc::shmdt(addr) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "shmdt: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <shmid>", args[0]);
    }
    let shmid: libc::c_int = args[1].parse().context("shmid")?;

    let addr = shm_attach(shmid)?;
    println!("Attached at {addr:p}");
    shm_detach(addr)?;
    println!("Detached");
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
    use super::{shm_attach, shm_detach};

    fn make_shm() -> libc::c_int {
        let id = unsafe { libc::shmget(libc::IPC_PRIVATE, 4096, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_shm(id: libc::c_int) {
        unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_attach_detach_roundtrip() {
        let id = make_shm();
        let addr = shm_attach(id).expect("attach");
        assert!(!addr.is_null());
        shm_detach(addr).expect("detach");
        remove_shm(id);
    }

    #[test]
    fn test_attach_invalid_id_fails() {
        assert!(shm_attach(-1).is_err());
    }
}
