//! TLPI §28.1 — Enable/disable process accounting with `acct(2)` `[A]`.
//!
//! `acct(2)` turns BSD-style process accounting on or off.  When enabled,
//! the kernel appends an `acct(5)` record to the specified file each time
//! a process terminates.  Passing `NULL` disables accounting.  Requires
//! `CAP_SYS_PACCT` (in practice: root or a user namespace with that cap).
//!
//! Usage: `acct_on [<logfile>]`
//!   With an argument: enable accounting to that file (created if needed).
//!   Without an argument: disable accounting.
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 2 {
        bail!("Usage: {} [<logfile>]", args[0]);
    }

    if let Some(path) = args.get(1) {
        // Create the file if it does not yet exist; acct(2) requires it to exist.
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .with_context(|| format!("create {path}"))?;

        let path_cstr = std::ffi::CString::new(path.as_str()).context("CString")?;
        // SAFETY: acct(2) requires CAP_SYS_PACCT; path_cstr is a valid NUL-terminated path.
        let ret = unsafe { libc::acct(path_cstr.as_ptr()) };
        anyhow::ensure!(
            ret == 0,
            "acct({}): {}",
            path,
            std::io::Error::last_os_error()
        );
        println!("Process accounting enabled → {path}");
    } else {
        // SAFETY: acct(NULL) disables accounting; requires CAP_SYS_PACCT.
        let ret = unsafe { libc::acct(std::ptr::null()) };
        anyhow::ensure!(
            ret == 0,
            "acct(NULL): {}",
            std::io::Error::last_os_error()
        );
        println!("Process accounting disabled");
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
