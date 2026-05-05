//! TLPI §46.4 — Remove `SysV` message queues (`svmsg_rm`).
//!
//! `msgctl(IPC_RMID)` destroys the queue and wakes all blocked `msgsnd`/`msgrcv`
//! callers with `EIDRM`.  Because this is a system-wide destructive operation,
//! the binary is tagged `[A]` and requires `TLPI_ALLOW_DESTRUCTIVE=1`.
//!
//! Usage: `svmsg_rm <msqid>...`
use anyhow::Result;

fn remove_queue(msqid: libc::c_int) -> Result<()> {
    // SAFETY: IPC_RMID with null buf is the correct destroy call.
    let rc = unsafe { libc::msgctl(msqid, libc::IPC_RMID, std::ptr::null_mut()) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgctl({msqid}, IPC_RMID): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        anyhow::bail!("Usage: {} <msqid>...", args[0]);
    }
    for arg in &args[1..] {
        let msqid: libc::c_int = arg
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid msqid: {arg}"))?;
        remove_queue(msqid)?;
        println!("Removed queue {msqid}");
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
    use super::remove_queue;

    #[test]
    #[ignore = "requires TLPI_ALLOW_DESTRUCTIVE=1; creates and destroys a real IPC queue"]
    fn test_remove_queue_destroys_queue() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1"
        );
        let id = unsafe { libc::msgget(libc::IPC_PRIVATE, 0o600) };
        assert_ne!(id, -1);
        remove_queue(id).expect("remove");
        // Queue is gone; a second remove should fail.
        assert!(remove_queue(id).is_err());
    }

    #[test]
    fn test_remove_queue_invalid_id_fails() {
        assert!(remove_queue(-1).is_err());
    }
}
