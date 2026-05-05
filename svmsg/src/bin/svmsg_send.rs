//! TLPI §46.2 — Send a message to a `SysV` message queue (`svmsg_send`).
//!
//! `msgsnd(2)` appends a typed message to the queue.  The message consists of
//! a `long` type field followed by up to `msg_qbytes` bytes of text data.
//! Pass `-n` to use `IPC_NOWAIT` (non-blocking).
//!
//! Usage: `svmsg_send [-n] <msqid> <msg-type> <msg-text>`
use anyhow::{Context, Result};

// Linux msgsnd mtext buffer — type field + data.
#[repr(C)]
struct MsgBuf {
    mtype: libc::c_long,
    mtext: [u8; 4096],
}

fn send_msg(msqid: libc::c_int, mtype: libc::c_long, text: &[u8], nowait: bool) -> Result<()> {
    let mut buf = MsgBuf {
        mtype,
        mtext: [0u8; 4096],
    };
    let len = text.len().min(4096);
    buf.mtext[..len].copy_from_slice(&text[..len]);

    let flags: libc::c_int = if nowait { libc::IPC_NOWAIT } else { 0 };
    // SAFETY: buf is correctly laid out; len ≤ mtext capacity.
    let rc = unsafe { libc::msgsnd(msqid, std::ptr::addr_of!(buf).cast(), len, flags) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgsnd: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut nowait = false;
    let mut rest = &args[1..];

    if rest.first().map(String::as_str) == Some("-n") {
        nowait = true;
        rest = &rest[1..];
    }
    if rest.len() != 3 {
        anyhow::bail!("Usage: {} [-n] <msqid> <msg-type> <msg-text>", args[0]);
    }

    let msqid: libc::c_int = rest[0].parse().context("msqid")?;
    let mtype: libc::c_long = rest[1].parse().context("msg-type")?;
    let text = rest[2].as_bytes();

    send_msg(msqid, mtype, text, nowait)?;
    println!("Sent: type={mtype}, text={:?}", rest[2]);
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
    use super::send_msg;

    fn make_queue() -> libc::c_int {
        // SAFETY: IPC_PRIVATE creates an anonymous queue.
        let id = unsafe { libc::msgget(libc::IPC_PRIVATE, 0o600) };
        assert_ne!(id, -1);
        id
    }

    fn remove_queue(id: libc::c_int) {
        // SAFETY: IPC_RMID on a known valid id.
        unsafe { libc::msgctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_send_msg_succeeds() {
        let id = make_queue();
        send_msg(id, 1, b"hello", false).expect("send");
        remove_queue(id);
    }

    #[test]
    fn test_send_msg_invalid_queue_fails() {
        assert!(send_msg(-1, 1, b"data", false).is_err());
    }
}
