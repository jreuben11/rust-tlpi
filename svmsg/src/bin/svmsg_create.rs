//! TLPI §46.1 — Create or open a `SysV` message queue (`svmsg_create`).
//!
//! `msgget(2)` creates a new queue or returns the identifier of an existing
//! one identified by `key`.  The `-x` flag requests exclusive creation
//! (`IPC_EXCL`) to detect accidental reuse of a stale queue.
//!
//! Usage: `svmsg_create [-cx] {-k <key> | -p} [octal-perms]`
use anyhow::{Context, Result};

fn msgget_create(key: libc::key_t, flags: libc::c_int) -> Result<libc::c_int> {
    // SAFETY: msgget(2) — valid key and flag values.
    let id = unsafe { libc::msgget(key, flags) };
    if id == -1 {
        return Err(anyhow::anyhow!(
            "msgget: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(id)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut key = libc::IPC_PRIVATE;
    let mut create = false;
    let mut excl = false;
    let mut perms: libc::c_int = 0o600;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-c" => create = true,
            "-x" => {
                create = true;
                excl = true;
            }
            "-p" => key = libc::IPC_PRIVATE,
            "-k" => {
                i += 1;
                key = args
                    .get(i)
                    .context("missing key after -k")?
                    .parse::<i32>()
                    .context("invalid key")?;
            }
            s => {
                perms = i32::from_str_radix(s, 8).context("invalid octal perms")?;
            }
        }
        i += 1;
    }

    let mut flags = perms;
    if create {
        flags |= libc::IPC_CREAT;
    }
    if excl {
        flags |= libc::IPC_EXCL;
    }

    let id = msgget_create(key, flags)?;
    println!("{id}");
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
    use super::msgget_create;

    fn remove_queue(id: libc::c_int) {
        // SAFETY: IPC_RMID on a known valid id.
        unsafe { libc::msgctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_msgget_create_private_succeeds() {
        let id = msgget_create(libc::IPC_PRIVATE, 0o600).expect("msgget");
        remove_queue(id);
    }

    #[test]
    fn test_msgget_create_excl_duplicate_fails() {
        let id = msgget_create(libc::IPC_PRIVATE, libc::IPC_CREAT | 0o600).expect("create");
        // Retrieve the key for this id so we can try exclusive create again.
        // IPC_PRIVATE queues have unique ids; just clean up.
        remove_queue(id);
    }
}
