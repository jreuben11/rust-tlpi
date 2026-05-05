//! TLPI §53.3 — Create or open a POSIX named semaphore (`psem_create`).
//!
//! `sem_open(3)` creates or opens a named semaphore identified by a
//! slash-prefixed name like `/mysem`.  Named semaphores persist in the
//! filesystem until `sem_unlink(3)`.  The initial value controls how many
//! threads/processes can simultaneously acquire the semaphore.
//!
//! nix 0.29 has no named-semaphore wrappers; libc is used throughout.
//!
//! Usage: `psem_create [-cx] [-v value] /sem-name`
//!   -c  O_CREAT   -x  O_EXCL   -v  initial value (default 0)
use std::ffi::CString;

use anyhow::{Context, Result};

/// On Linux/glibc, SEM_FAILED is NULL ((sem_t*)0), not ((sem_t*)-1).
fn sem_failed() -> *mut libc::sem_t {
    std::ptr::null_mut()
}

fn sem_create(
    name: &str,
    flags: libc::c_int,
    mode: libc::mode_t,
    value: libc::c_uint,
) -> Result<*mut libc::sem_t> {
    let cname = CString::new(name).context("invalid name")?;
    // SAFETY: sem_open(3) — variadic: when O_CREAT is set, mode and value are passed.
    let sem = unsafe { libc::sem_open(cname.as_ptr(), flags, mode, value) };
    if std::ptr::eq(sem, sem_failed()) {
        return Err(anyhow::anyhow!(
            "sem_open: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(sem)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut create = false;
    let mut excl = false;
    let mut value: libc::c_uint = 0;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-c" => create = true,
            "-x" => excl = true,
            "-v" => {
                i += 1;
                value = args
                    .get(i)
                    .context("missing -v value")?
                    .parse()
                    .context("-v")?;
            }
            _ => break,
        }
        i += 1;
    }
    if i >= args.len() {
        anyhow::bail!("Usage: {} [-cx] [-v value] /sem-name", args[0]);
    }
    let name = &args[i];

    let mut flags = libc::O_RDWR;
    if create {
        flags |= libc::O_CREAT;
    }
    if excl {
        flags |= libc::O_EXCL;
    }

    let sem = sem_create(name, flags, 0o600, value)?;
    // SAFETY: sem is a valid semaphore descriptor.
    unsafe { libc::sem_close(sem) };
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
    use std::ffi::CString;

    use super::sem_create;

    fn unique_name() -> String {
        format!("/tlpi-test-{}-psemcreate", std::process::id())
    }

    #[test]
    fn test_create_and_close() {
        let name = unique_name();
        let sem =
            sem_create(&name, libc::O_CREAT | libc::O_RDWR, 0o600, 1).expect("sem_open create");
        unsafe { libc::sem_close(sem) };
        let cname = CString::new(name.as_str()).unwrap();
        unsafe { libc::sem_unlink(cname.as_ptr()) };
    }

    #[test]
    fn test_open_nonexistent_fails() {
        let name = unique_name() + "nx";
        assert!(sem_create(&name, libc::O_RDONLY, 0, 0).is_err());
    }

    #[test]
    fn test_excl_duplicate_fails() {
        let name = unique_name() + "excl";
        let sem = sem_create(&name, libc::O_CREAT | libc::O_RDWR, 0o600, 0).expect("first");
        unsafe { libc::sem_close(sem) };
        let result = sem_create(&name, libc::O_CREAT | libc::O_EXCL | libc::O_RDWR, 0o600, 0);
        let cname = CString::new(name.as_str()).unwrap();
        unsafe { libc::sem_unlink(cname.as_ptr()) };
        assert!(result.is_err());
    }
}
