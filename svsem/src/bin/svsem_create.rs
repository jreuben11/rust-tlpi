//! TLPI §47.1 — Create or open a `SysV` semaphore set (`svsem_create`).
//!
//! `semget(2)` creates a new set of `nsems` semaphores or returns the ID of an
//! existing set matching the key.  All semaphores are initialised to 0 by the
//! kernel; the caller is responsible for initialising them before use.
//!
//! Usage: `svsem_create [-cx] {-k <key> | -p} <nsems> [octal-perms]`
use anyhow::{Context, Result};

fn semget_create(key: libc::key_t, nsems: libc::c_int, flags: libc::c_int) -> Result<libc::c_int> {
    // SAFETY: semget(2) — valid key, nsems, and flag values.
    let id = unsafe { libc::semget(key, nsems, flags) };
    if id == -1 {
        return Err(anyhow::anyhow!(
            "semget: {}",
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
    let mut nsems: libc::c_int = 1;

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
                    .context("-k needs value")?
                    .parse()
                    .context("key")?;
            }
            s => {
                if let Ok(n) = s.parse::<i32>() {
                    nsems = n;
                } else {
                    perms = i32::from_str_radix(s, 8).context("invalid octal perms")?;
                }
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

    let id = semget_create(key, nsems, flags)?;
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
    use super::semget_create;

    fn remove_sem(id: libc::c_int) {
        // SAFETY: IPC_RMID destroys the semaphore set.
        unsafe { libc::semctl(id, 0, libc::IPC_RMID) };
    }

    #[test]
    fn test_semget_create_private_succeeds() {
        let id = semget_create(libc::IPC_PRIVATE, 1, 0o600).expect("semget");
        remove_sem(id);
    }

    #[test]
    fn test_semget_create_invalid_nsems_fails() {
        // nsems=0 with IPC_PRIVATE is invalid on Linux.
        assert!(semget_create(libc::IPC_PRIVATE, 0, 0o600).is_err());
    }
}
