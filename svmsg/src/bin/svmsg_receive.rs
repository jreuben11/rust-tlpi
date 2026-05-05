//! TLPI §46.3 — Receive a message from a `SysV` message queue (`svmsg_receive`).
//!
//! `msgrcv(2)` removes the first message of the requested type from the queue.
//! Type 0 means "any type"; a negative type means "lowest type ≤ |type|".
//! Pass `-n` for `IPC_NOWAIT` (non-blocking); `-e` to truncate oversize messages
//! (`MSG_NOERROR`) instead of returning `E2BIG`.
//!
//! Usage: `svmsg_receive [-n] [-e] [-t <type>] <msqid>`
use anyhow::{Context, Result};

const MAX_TEXT: usize = 4096;

#[repr(C)]
struct MsgBuf {
    mtype: libc::c_long,
    mtext: [u8; MAX_TEXT],
}

fn recv_msg(
    msqid: libc::c_int,
    mtype: libc::c_long,
    flags: libc::c_int,
) -> Result<(libc::c_long, Vec<u8>)> {
    let mut buf = MsgBuf {
        mtype: 0,
        mtext: [0u8; MAX_TEXT],
    };
    // SAFETY: buf has correct layout; MAX_TEXT is the mtext capacity.
    let n = unsafe {
        libc::msgrcv(
            msqid,
            std::ptr::addr_of_mut!(buf).cast(),
            MAX_TEXT,
            mtype,
            flags,
        )
    };
    if n < 0 {
        return Err(anyhow::anyhow!(
            "msgrcv: {}",
            std::io::Error::last_os_error()
        ));
    }
    // n >= 0 was checked above.
    Ok((
        buf.mtype,
        buf.mtext[..usize::try_from(n).expect("n >= 0")].to_vec(),
    ))
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut nowait = false;
    let mut noerror = false;
    let mut mtype: libc::c_long = 0;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-n" => nowait = true,
            "-e" => noerror = true,
            "-t" => {
                i += 1;
                mtype = args
                    .get(i)
                    .context("missing value after -t")?
                    .parse()
                    .context("-t")?;
            }
            _ => break,
        }
        i += 1;
    }
    if i >= args.len() {
        anyhow::bail!("Usage: {} [-n] [-e] [-t type] <msqid>", args[0]);
    }
    let msqid: libc::c_int = args[i].parse().context("msqid")?;

    let mut flags = 0;
    if nowait {
        flags |= libc::IPC_NOWAIT;
    }
    if noerror {
        flags |= libc::MSG_NOERROR;
    }

    let (received_type, data) = recv_msg(msqid, mtype, flags)?;
    println!(
        "type={received_type} text={:?}",
        String::from_utf8_lossy(&data)
    );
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
    use super::recv_msg;

    fn make_queue() -> libc::c_int {
        let id = unsafe { libc::msgget(libc::IPC_PRIVATE, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_queue(id: libc::c_int) {
        unsafe { libc::msgctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    fn send_msg(msqid: libc::c_int, mtype: libc::c_long, text: &[u8]) {
        #[repr(C)]
        struct Buf {
            mtype: libc::c_long,
            mtext: [u8; 64],
        }
        let mut buf = Buf {
            mtype,
            mtext: [0u8; 64],
        };
        let len = text.len().min(64);
        buf.mtext[..len].copy_from_slice(&text[..len]);
        unsafe { libc::msgsnd(msqid, std::ptr::addr_of!(buf).cast(), len, 0) };
    }

    #[test]
    fn test_recv_msg_roundtrip() {
        let id = make_queue();
        send_msg(id, 1, b"hello");
        let (t, data) = recv_msg(id, 0, 0).expect("recv");
        assert_eq!(t, 1);
        assert_eq!(&data, b"hello");
        remove_queue(id);
    }

    #[test]
    fn test_recv_msg_nowait_empty_fails() {
        let id = make_queue();
        assert!(recv_msg(id, 0, libc::IPC_NOWAIT).is_err());
        remove_queue(id);
    }
}
