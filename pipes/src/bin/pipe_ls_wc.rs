//! TLPI §44.4 — Replicate `ls | wc -l` using `std::process::Command`.
//!
//! The shell pipe operator is syntactic sugar for `pipe(2)` + `fork(2)` +
//! `dup2(2)` to connect one process's stdout to the next's stdin. Rust's
//! `std::process::Command` exposes the same mechanism: `Stdio::piped()` causes
//! the runtime to call `pipe(2)` and attach the write end to the child's stdout
//! fd. Passing the resulting `ChildStdout` directly as `stdin` of the next
//! command wires the pipe without any explicit `dup2` calls in user code.
//!
//! Key syscalls: `pipe(2)`, `fork(2)`, `dup2(2)`, `execve(2)`, `waitpid(2)`.
//!
//! Usage: `pipe_ls_wc`
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let mut ls = Command::new("ls")
        // `Stdio::piped()` creates a pipe and connects its write end to ls's
        // stdout fd 1; the read end is returned as `child.stdout`.
        .stdout(Stdio::piped())
        .spawn()
        .context("spawn ls")?;

    // Take ownership of the read end before spawning `wc`; the `take()` is
    // needed because `ls` also holds a reference to the `ChildStdout`.
    let ls_stdout = ls.stdout.take().context("ls stdout")?;

    // Passing `ls_stdout` as stdin makes the runtime connect the pipe read end
    // to `wc`'s stdin fd 0 via `dup2(2)`, mirroring the shell pipe operator.
    let wc = Command::new("wc")
        .arg("-l")
        .stdin(ls_stdout)
        .output()
        .context("wc -l")?;

    // Wait for `ls` to finish; `wc` has already been waited via `.output()`.
    ls.wait().context("wait ls")?;
    print!("{}", String::from_utf8_lossy(&wc.stdout));
    Ok(())
}
