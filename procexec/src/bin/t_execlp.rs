//! TLPI §27.2 — `execvp(3)`: exec a program found by searching `PATH`.
//!
//! `execlp(3)` in C is like `execl` but searches the directories listed in
//! `PATH` if the filename contains no `/`. The direct Rust equivalent is
//! `nix::unistd::execvp`, which takes a filename (without `/`) and searches
//! `PATH` automatically.
//!
//! This demo searches `PATH` for `printenv` and execs it with `USER` as the
//! argument, printing the current user name. Passing a bare name (not a full
//! path) exercises the `PATH`-search code path; passing a full path would
//! bypass it and exec directly.
//!
//! Key syscall: `execve(2)` (via `execvp` PATH-search wrapper).
//!
//! Usage: `t_execlp`
use std::ffi::CString;

use anyhow::Result;
use nix::unistd::execvp;

fn main() -> Result<()> {
    let file = CString::new("printenv").map_err(|e| anyhow::anyhow!("{e}"))?;
    let argv = [
        CString::new("printenv").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("USER").map_err(|e| anyhow::anyhow!("{e}"))?,
    ];

    // execvp searches each directory in PATH for "printenv" and execs the
    // first match; the code after this line is only reached on error.
    execvp(&file, &argv).map_err(|e| anyhow::anyhow!("execvp: {e}"))?;
    unreachable!("execvp only returns on error")
}
