//! TLPI §46.5 — Change the capacity of a `SysV` message queue (`svmsg_chqbytes`).
//!
//! `msgctl(IPC_SET)` updates writable fields of the queue's `msqid_ds` structure.
//! `msg_qbytes` controls the maximum total byte capacity of all messages in the
//! queue; raising it above the system default requires `CAP_SYS_RESOURCE`.
//!
//! Usage: `svmsg_chqbytes <msqid> <max-bytes>`
use anyhow::{Context, Result};

fn set_qbytes(msqid: libc::c_int, qbytes: libc::msglen_t) -> Result<()> {
    let mut ds: libc::msqid_ds = unsafe { std::mem::zeroed() };
    // First read current settings so IPC_SET doesn't clobber permissions.
    // SAFETY: IPC_STAT fills ds with the current queue metadata.
    let rc = unsafe { libc::msgctl(msqid, libc::IPC_STAT, &raw mut ds) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgctl IPC_STAT: {}",
            std::io::Error::last_os_error()
        ));
    }
    ds.msg_qbytes = qbytes;
    // SAFETY: IPC_SET applies the modified ds; the struct was fully populated by IPC_STAT.
    let rc = unsafe { libc::msgctl(msqid, libc::IPC_SET, &raw mut ds) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgctl IPC_SET: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} <msqid> <max-bytes>", args[0]);
    }
    let msqid: libc::c_int = args[1].parse().context("msqid")?;
    let qbytes: libc::msglen_t = args[2].parse().context("max-bytes")?;
    set_qbytes(msqid, qbytes)?;
    println!("msg_qbytes set to {qbytes}");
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
    use super::set_qbytes;

    fn make_queue() -> libc::c_int {
        let id = unsafe { libc::msgget(libc::IPC_PRIVATE, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_queue(id: libc::c_int) {
        unsafe { libc::msgctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_set_qbytes_succeeds() {
        let id = make_queue();
        set_qbytes(id, 1024).expect("set_qbytes");
        let mut ds: libc::msqid_ds = unsafe { std::mem::zeroed() };
        unsafe { libc::msgctl(id, libc::IPC_STAT, &raw mut ds) };
        assert_eq!(ds.msg_qbytes, 1024);
        remove_queue(id);
    }

    #[test]
    fn test_set_qbytes_invalid_id_fails() {
        assert!(set_qbytes(-1, 1024).is_err());
    }
}
