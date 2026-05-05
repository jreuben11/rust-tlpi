//! TLPI §46.6 — Display `SysV` message queue metadata (`svmsg_info`).
//!
//! `msgctl(IPC_STAT)` populates a `msqid_ds` structure with the queue's
//! current statistics: message count, byte count, capacity, timestamps, and
//! the PIDs of the last sender and receiver.
//!
//! Usage: `svmsg_info <msqid>`
use anyhow::{Context, Result};

fn queue_stat(msqid: libc::c_int) -> Result<libc::msqid_ds> {
    let mut ds: libc::msqid_ds = unsafe { std::mem::zeroed() };
    // SAFETY: IPC_STAT writes the full msqid_ds; null check is done via return value.
    let rc = unsafe { libc::msgctl(msqid, libc::IPC_STAT, &raw mut ds) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgctl IPC_STAT: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(ds)
}

fn print_queue_info(msqid: libc::c_int, ds: &libc::msqid_ds) {
    println!("msqid:          {msqid}");
    println!("msg_qnum:       {}", ds.msg_qnum);
    println!("msg_qbytes:     {}", ds.msg_qbytes);
    println!("msg_lspid:      {}", ds.msg_lspid);
    println!("msg_lrpid:      {}", ds.msg_lrpid);
    println!("msg_stime:      {}", ds.msg_stime);
    println!("msg_rtime:      {}", ds.msg_rtime);
    println!("msg_ctime:      {}", ds.msg_ctime);
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <msqid>", args[0]);
    }
    let msqid: libc::c_int = args[1].parse().context("msqid")?;
    let ds = queue_stat(msqid)?;
    print_queue_info(msqid, &ds);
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
    use super::queue_stat;

    fn make_queue() -> libc::c_int {
        let id = unsafe { libc::msgget(libc::IPC_PRIVATE, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_queue(id: libc::c_int) {
        unsafe { libc::msgctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_queue_stat_fresh_queue_zero_msgs() {
        let id = make_queue();
        let ds = queue_stat(id).expect("stat");
        assert_eq!(ds.msg_qnum, 0);
        remove_queue(id);
    }

    #[test]
    fn test_queue_stat_invalid_id_fails() {
        assert!(queue_stat(-1).is_err());
    }
}
