//! TLPI §27.2 — `execve(2)`: replace process image via `nix::unistd::execve`.
//!
//! Execs `/bin/echo` with a fixed argument list.
use std::ffi::CString;

use anyhow::Result;
use nix::unistd::execve;

fn main() -> Result<()> {
    let path = CString::new("/bin/echo").unwrap();
    let argv: Vec<CString> = ["echo", "hello", "from", "execve"]
        .iter()
        .map(|s| CString::new(*s).unwrap())
        .collect();
    let envp: Vec<CString> = vec![CString::new("HOME=/tmp").unwrap()];

    // nix::unistd::execve accepts &[CString] — no raw pointer arrays needed.
    execve(&path, &argv, &envp).map_err(|e| anyhow::anyhow!("execve: {e}"))?;
    unreachable!("execve only returns on error")
}
