//! TLPI §27.2 — `execvp(3)`: exec a program found by searching `PATH`.
//!
//! `execlp(3)` in C is like `execl` but searches the directories listed in
//! `PATH` if the filename contains no `/`. The direct Rust equivalent is
//! `nix::unistd::execvp`, which takes a filename (without `/`) and searches
//! `PATH` automatically.
//!
//! This demo searches `PATH` for `echo` and execs it with a fixed argument,
//! demonstrating that a bare name (not a full `/bin/echo` path) triggers
//! the PATH-search code path; passing a full path would bypass it.
//!
//! Key syscall: `execve(2)` (via `execvp` PATH-search wrapper).
//!
//! Usage: `t_execlp`
use std::ffi::CString;

use anyhow::Result;
use nix::unistd::execvp;

fn main() -> Result<()> {
    let file = CString::new("echo").map_err(|e| anyhow::anyhow!("{e}"))?;
    let argv = [
        CString::new("echo").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("hello from execlp").map_err(|e| anyhow::anyhow!("{e}"))?,
    ];

    // execvp searches each directory in PATH for "echo" and execs the
    // first match; the code after this line is only reached on error.
    execvp(&file, &argv).map_err(|e| anyhow::anyhow!("execvp: {e}"))?;
    unreachable!("execvp only returns on error")
}
