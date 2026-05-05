//! TLPI §47.3 — Bulk-initialize all semaphores in a set (`svsem_setall`).
//!
//! `semctl(SETALL)` sets all semaphore values atomically from an array of
//! `c_ushort` values.  This is the correct way to initialize a freshly created
//! set before making it available to other processes.
//!
//! Usage: `svsem_setall <semid> <val>...`
use anyhow::{Context, Result};

fn setall(semid: libc::c_int, vals: &[libc::c_ushort]) -> Result<()> {
    // SAFETY: SETALL reads nsems values from the pointer; vals.len() must equal nsems.
    let rc = unsafe {
        libc::semctl(semid, 0, 17 /* SETALL */, vals.as_ptr())
    };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl SETALL: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(test)]
fn getall(semid: libc::c_int, nsems: usize) -> Result<Vec<libc::c_ushort>> {
    let mut vals = vec![0u16; nsems];
    // SAFETY: GETALL writes nsems values into the buffer.
    let rc = unsafe {
        libc::semctl(semid, 0, 13 /* GETALL */, vals.as_mut_ptr())
    };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "semctl GETALL: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(vals)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        anyhow::bail!("Usage: {} <semid> <val>...", args[0]);
    }
    let semid: libc::c_int = args[1].parse().context("semid")?;
    let vals: Vec<libc::c_ushort> = args[2..]
        .iter()
        .map(|s| s.parse().context("val"))
        .collect::<Result<_>>()?;
    setall(semid, &vals)?;
    println!("Set {} semaphores", vals.len());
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
    use super::{getall, setall};

    fn make_sem(n: libc::c_int) -> libc::c_int {
        let id = unsafe { libc::semget(libc::IPC_PRIVATE, n, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_sem(id: libc::c_int) {
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_setall_getall_roundtrip() {
        let id = make_sem(3);
        setall(id, &[1, 2, 3]).expect("setall");
        let got = getall(id, 3).expect("getall");
        assert_eq!(got, [1, 2, 3]);
        remove_sem(id);
    }

    #[test]
    fn test_setall_invalid_id_fails() {
        assert!(setall(-1, &[0]).is_err());
    }
}
