//! TLPI §27.2 — `execve(2)`: replace the calling process's image with a new program.
//!
//! `execve(2)` is the fundamental exec syscall. It loads a new program into
//! the current process's address space, replacing text, data, stack, and heap.
//! The PID remains the same; open file descriptors (unless `O_CLOEXEC`) are
//! preserved. The new program receives three arguments: path, `argv`, `envp`.
//! All three must be null-terminated C strings; `nix::unistd::execve` takes
//! `&[CString]` slices and handles the conversion, avoiding raw pointer arrays.
//! On success, `execve(2)` never returns; the calling code after it is
//! unreachable.
//!
//! Key syscall: `execve(2)`.
//!
//! Usage: `t_execve`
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

    // `execve(2)` replaces this process image; the code after this call is only
    // reached if execve fails (e.g., ENOENT, EACCES). On success it never returns.
    execve(&path, &argv, &envp).map_err(|e| anyhow::anyhow!("execve: {e}"))?;
    unreachable!("execve only returns on error")
}
