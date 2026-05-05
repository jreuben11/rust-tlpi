//! TLPI §46.8 — File-serving server over `SysV` message queues (`svmsg_file_server`).
//!
//! The server creates a well-known message queue (key `SERVER_KEY`), then loops
//! accepting `requestMsg` messages from clients.  Each request names a file and
//! supplies the client's private queue ID.  The server forks a child per request;
//! the child opens the file and sends its contents back as `RESP_MT_DATA` messages,
//! finishing with a zero-length `RESP_MT_END` or a `RESP_MT_FAILURE` on error.
//! The concurrent fork-per-request model lets multiple clients be served in parallel.
//!
//! Usage: `svmsg_file_server`  (pair with `svmsg_file_client`)
use std::path::Path;

use anyhow::Result;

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

fn send_response(client_id: libc::c_int, mtype: libc::c_long, data: &[u8]) {
    let mut resp = ResponseMsg {
        mtype,
        data: [0u8; RESP_MSG_SIZE],
    };
    let len = data.len().min(RESP_MSG_SIZE);
    resp.data[..len].copy_from_slice(&data[..len]);
    // SAFETY: resp has correct layout; len ≤ data capacity.
    unsafe {
        libc::msgsnd(client_id, std::ptr::addr_of!(resp).cast(), len, 0);
    }
}

fn serve_request(req: &RequestMsg) {
    let end = req
        .pathname
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(libc::PATH_MAX as usize);
    let Ok(path) = std::str::from_utf8(&req.pathname[..end]) else {
        send_response(req.client_id, RESP_MT_FAILURE, b"bad pathname encoding");
        return;
    };

    let Ok(content) = std::fs::read(Path::new(path)) else {
        let msg = format!("open {path}: cannot read");
        send_response(req.client_id, RESP_MT_FAILURE, msg.as_bytes());
        return;
    };

    for chunk in content.chunks(RESP_MSG_SIZE) {
        send_response(req.client_id, RESP_MT_DATA, chunk);
    }
    // Zero-length END sentinel.
    send_response(req.client_id, RESP_MT_END, &[]);
}

fn run() -> Result<()> {
    // SAFETY: msgget with IPC_CREAT|IPC_EXCL creates a new queue exclusively.
    let server_id = unsafe { libc::msgget(SERVER_KEY, libc::IPC_CREAT | libc::IPC_EXCL | 0o666) };
    if server_id == -1 {
        return Err(anyhow::anyhow!(
            "msgget: {}",
            std::io::Error::last_os_error()
        ));
    }

    println!("Server started (msqid={server_id}). Waiting for requests...");

    loop {
        let mut req = RequestMsg {
            mtype: 0,
            client_id: 0,
            pathname: [0u8; libc::PATH_MAX as usize],
        };
        // SAFETY: msgrcv fills req; REQ_MSG_SIZE is the mtext portion size.
        let msg_len = unsafe {
            libc::msgrcv(
                server_id,
                std::ptr::addr_of_mut!(req).cast(),
                REQ_MSG_SIZE,
                0,
                0,
            )
        };
        if msg_len < 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            eprintln!("msgrcv: {err}");
            break;
        }

        // SAFETY: fork(2) — child process diverges here.
        let pid = unsafe { libc::fork() };
        match pid {
            -1 => {
                eprintln!("fork: {}", std::io::Error::last_os_error());
                break;
            }
            0 => {
                // Child: serve the request and exit.
                serve_request(&req);
                // SAFETY: _exit avoids double-flush of parent's stdio buffers.
                unsafe { libc::_exit(0) };
            }
            _ => {
                // Parent: loop to accept next request.
            }
        }
    }

    // SAFETY: clean up the server queue on exit.
    unsafe { libc::msgctl(server_id, libc::IPC_RMID, std::ptr::null_mut()) };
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
    // Integration test: requires a running server; excluded from unit test suite.
    // Covered by the client binary in end-to-end manual testing.
}
