//! TLPI §48.1 — Create a `SysV` shared memory segment (`svshm_create`).
//!
//! `shmget(2)` creates a new segment or returns the ID of an existing one.
//! The segment persists until explicitly removed with `shmctl(IPC_RMID)`;
//! it is not cleaned up when the last process detaches.
//!
//! Usage: `svshm_create [-cx] {-k <key> | -p} <size> [octal-perms]`
use anyhow::{Context, Result};

fn shmget_create(key: libc::key_t, size: libc::size_t, flags: libc::c_int) -> Result<libc::c_int> {
    // SAFETY: shmget(2) — valid key, size, and flags.
    let id = unsafe { libc::shmget(key, size, flags) };
    if id == -1 {
        return Err(anyhow::anyhow!(
            "shmget: {}",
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
    let mut size: libc::size_t = 4096;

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
                if let Ok(n) = s.parse::<usize>() {
                    size = n;
                } else {
                    perms = i32::from_str_radix(s, 8).context("perms")?;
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

    let id = shmget_create(key, size, flags)?;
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
    use super::shmget_create;

    fn remove_shm(id: libc::c_int) {
        // SAFETY: IPC_RMID removes the segment.
        unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    }

    #[test]
    fn test_shmget_create_private_succeeds() {
        let id = shmget_create(libc::IPC_PRIVATE, 4096, 0o600).expect("shmget");
        remove_shm(id);
    }

    #[test]
    fn test_shmget_create_zero_size_fails() {
        assert!(shmget_create(libc::IPC_PRIVATE, 0, 0o600).is_err());
    }
}
