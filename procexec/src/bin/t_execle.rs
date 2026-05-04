//! TLPI §27.2 — `execve(2)` with a custom environment vector (`execle` variant).
//!
//! `execle(3)` in C allows the caller to pass an explicit `envp` array instead
//! of inheriting the current environment. The Rust equivalent is
//! `nix::unistd::execve`, which takes both `argv` and `envp` as `&[CString]`.
//!
//! This demo execs `/usr/bin/printenv GREET BYE` with a minimal custom
//! environment `["GREET=salut", "BYE=adieu"]`. Because the new process image
//! starts with only those two variables, `printenv` prints exactly those values,
//! demonstrating that `execve` completely replaces the environment.
//!
//! Key syscall: `execve(2)`.
//!
//! Usage: `t_execle`
use std::ffi::CString;

use anyhow::Result;
use nix::unistd::execve;

fn main() -> Result<()> {
    let path = CString::new("/usr/bin/printenv").map_err(|e| anyhow::anyhow!("{e}"))?;
    let argv = [
        CString::new("printenv").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("GREET").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("BYE").map_err(|e| anyhow::anyhow!("{e}"))?,
    ];
    // Custom environment completely replaces the caller's env in the new image.
    let envp = [
        CString::new("GREET=salut").map_err(|e| anyhow::anyhow!("{e}"))?,
        CString::new("BYE=adieu").map_err(|e| anyhow::anyhow!("{e}"))?,
    ];

    // execve replaces this process image; code after this line is only reached on error.
    execve(&path, &argv, &envp).map_err(|e| anyhow::anyhow!("execve: {e}"))?;
    unreachable!("execve only returns on error")
}
