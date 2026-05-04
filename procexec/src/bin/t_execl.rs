//! TLPI §27.2 — `execv(3)`: exec with an explicit path and argument list.
//!
//! The `execl(3)` C library function is a varargs wrapper around `execve(2)`
//! that passes the caller's environment. Rust has no varargs exec, so the
//! direct equivalent is `nix::unistd::execv` which takes a `&[CString]` slice.
//!
//! This demo modifies `USER` in the environment and then execs `/usr/bin/printenv`
//! to print the `USER` and `SHELL` variables, showing that the modified value
//! carries through to the new program image.
//!
//! Key syscall: `execve(2)` (via the `execv` wrapper that inherits env).
//!
//! Usage: `t_execl`
use std::ffi::CString;

use anyhow::Result;
use nix::unistd::execv;

fn main() -> Result<()> {
    let initial_user = std::env::var("USER").unwrap_or_default();
    println!("Initial value of USER: {initial_user}");

    // Modify USER in our environment; execv inherits the calling process's env.
    // SAFETY: single-threaded at this point; no concurrent env readers.
    unsafe { std::env::set_var("USER", "britta") };

    let path = CString::new("/usr/bin/printenv").map_err(|e| anyhow::anyhow!("{e}"))?;
    let argv = [
        CString::new("printenv").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("USER").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("SHELL").map_err(|e| anyhow::anyhow!("{e}"))?,
    ];

    // execv replaces this process image; code after this line is only reached on error.
    execv(&path, &argv).map_err(|e| anyhow::anyhow!("execv: {e}"))?;
    unreachable!("execv only returns on error")
}
