//! TLPI §46.9 — File-server client over `SysV` message queues (`svmsg_file_client`).
//!
//! Creates a private reply queue (`IPC_PRIVATE`), sends a `requestMsg` to the
//! server's well-known queue, then reads response messages until `RESP_MT_END`
//! arrives.  The queue is removed via `atexit`-equivalent cleanup on exit.
//!
//! Usage: `svmsg_file_client <pathname>`
use anyhow::{Context, Result};

const SERVER_KEY: libc::key_t = 0x1aaa_aaa1;
const RESP_MSG_SIZE: usize = 8192;
const RESP_MT_FAILURE: libc::c_long = 1;
const RESP_MT_DATA: libc::c_long = 2;
const RESP_MT_END: libc::c_long = 3;

#[repr(C)]
struct RequestMsg {
    mtype: libc::c_long,
    client_id: libc::c_int,
    pathname: [u8; libc::PATH_MAX as usize],
}

const REQ_MSG_SIZE: usize = std::mem::size_of::<libc::c_int>() + libc::PATH_MAX as usize;

#[repr(C)]
struct ResponseMsg {
    mtype: libc::c_long,
    data: [u8; RESP_MSG_SIZE],
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <pathname>", args[0]);
    }
    let path = args[1].as_bytes();
    if path.len() >= libc::PATH_MAX as usize {
        anyhow::bail!("pathname too long");
    }

    // Open server queue (must already exist).
    // SAFETY: msgget with flags=0 just looks up an existing queue by key.
    let server_id = unsafe {
        libc::msgget(
            SERVER_KEY,
            i32::try_from(libc::S_IWUSR).expect("S_IWUSR fits i32"),
        )
    };
    if server_id == -1 {
        return Err(anyhow::anyhow!(
            "msgget server: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Create private reply queue.
    // SAFETY: IPC_PRIVATE always succeeds (subject to system limits).
    let client_id = unsafe {
        libc::msgget(
            libc::IPC_PRIVATE,
            i32::try_from(libc::S_IRUSR).expect("fits") | 0o060,
        )
    };
    if client_id == -1 {
        return Err(anyhow::anyhow!(
            "msgget client: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Build and send request.
    let mut req = RequestMsg {
        mtype: 1,
        client_id,
        pathname: [0u8; libc::PATH_MAX as usize],
    };
    req.pathname[..path.len()].copy_from_slice(path);

    // SAFETY: req layout matches the server's expectation.
    let rc = unsafe { libc::msgsnd(server_id, std::ptr::addr_of!(req).cast(), REQ_MSG_SIZE, 0) };
    if rc == -1 {
        return Err(anyhow::anyhow!(
            "msgsnd: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Receive response messages.
    let mut total_bytes = 0usize;
    let mut num_msgs = 0usize;
    loop {
        let mut resp = ResponseMsg {
            mtype: 0,
            data: [0u8; RESP_MSG_SIZE],
        };
        // SAFETY: msgrcv fills resp; RESP_MSG_SIZE is the mtext capacity.
        let n = unsafe {
            libc::msgrcv(
                client_id,
                std::ptr::addr_of_mut!(resp).cast(),
                RESP_MSG_SIZE,
                0,
                0,
            )
        };
        if n < 0 {
            return Err(anyhow::anyhow!(
                "msgrcv: {}",
                std::io::Error::last_os_error()
            ));
        }

        // n >= 0 was checked above.
        let n_usize = usize::try_from(n).expect("n >= 0");
        match resp.mtype {
            RESP_MT_FAILURE => {
                let msg = String::from_utf8_lossy(&resp.data[..n_usize]);
                anyhow::bail!("server error: {msg}");
            }
            RESP_MT_DATA => {
                use std::io::Write;
                std::io::stdout()
                    .write_all(&resp.data[..n_usize])
                    .context("stdout")?;
                total_bytes += n_usize;
                num_msgs += 1;
            }
            RESP_MT_END => break,
            t => anyhow::bail!("unexpected message type {t}"),
        }
    }

    // SAFETY: IPC_RMID removes the client queue.
    unsafe { libc::msgctl(client_id, libc::IPC_RMID, std::ptr::null_mut()) };
    eprintln!("Received {total_bytes} bytes in {num_msgs} messages");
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
    // Client requires a running svmsg_file_server; tested via end-to-end manual run.
}
