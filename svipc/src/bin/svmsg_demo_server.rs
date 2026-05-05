//! TLPI §45.1 — Demonstration `SysV` message queue server (`svmsg_demo_server`).
//!
//! Generates an IPC key via `ftok(3)` from a well-known file and creates a
//! message queue with `msgget(2)`.  If a queue with that key already exists it
//! is removed and re-created, demonstrating the exclusive-creation pattern
//! recommended by TLPI §45.1 to avoid collisions with stale queues.
//!
//! Usage: `svmsg_demo_server <key-file>`
use std::ffi::CString;

use anyhow::{Context, Result};

const PROJ_ID: libc::c_int = 1;
const MQ_PERMS: libc::c_int = 0o620; // rw--w----

fn make_key(path: &str) -> Result<libc::key_t> {
    let cpath = CString::new(path).context("path NUL")?;
    // SAFETY: cpath is NUL-terminated; ftok(3) is safe to call on any valid path.
    let key = unsafe { libc::ftok(cpath.as_ptr(), PROJ_ID) };
    if key == -1 {
        return Err(anyhow::anyhow!("ftok: {}", std::io::Error::last_os_error()));
    }
    Ok(key)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: {} <key-file>", args[0]);
    }

    let key = make_key(&args[1])?;

    // Loop: try IPC_CREAT | IPC_EXCL; on EEXIST delete old queue and retry.
    let msqid = loop {
        // SAFETY: msgget(2) — key and flags are valid integers.
        let id = unsafe { libc::msgget(key, libc::IPC_CREAT | libc::IPC_EXCL | MQ_PERMS) };
        if id != -1 {
            break id;
        }
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EEXIST) {
            // SAFETY: msgget with existing key, no flags — just get the id.
            let old = unsafe { libc::msgget(key, 0) };
            if old == -1 {
                return Err(anyhow::anyhow!(
                    "msgget (get old): {}",
                    std::io::Error::last_os_error()
                ));
            }
            // SAFETY: IPC_RMID destroys the queue identified by old; null buf is correct.
            let rc = unsafe { libc::msgctl(old, libc::IPC_RMID, std::ptr::null_mut()) };
            if rc == -1 {
                return Err(anyhow::anyhow!(
                    "msgctl IPC_RMID: {}",
                    std::io::Error::last_os_error()
                ));
            }
            println!("Removed old message queue (id={old})");
        } else {
            return Err(anyhow::anyhow!("msgget: {err}"));
        }
    };

    println!("Queue created with id {msqid}");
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
    use super::make_key;

    #[test]
    fn test_make_key_returns_valid_key() {
        let key = make_key("/etc/passwd").expect("make_key");
        assert_ne!(key, -1);
    }

    #[test]
    fn test_make_key_nonexistent_is_error() {
        assert!(make_key("/nonexistent-zzz/file").is_err());
    }
}
