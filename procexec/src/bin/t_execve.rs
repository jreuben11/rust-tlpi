//! TLPI §27.2 — `execve(2)`: replace process image.
//!
//! Exec's `/bin/echo` with a fixed argument list.
use anyhow::Result;
use std::ffi::CString;

fn main() -> Result<()> {
    let path = CString::new("/bin/echo").unwrap();
    let argv: Vec<CString> = ["echo", "hello", "from", "execve"]
        .iter()
        .map(|s| CString::new(*s).unwrap())
        .collect();
    let envp: Vec<CString> = vec![CString::new("HOME=/tmp").unwrap()];

    let argv_ptrs: Vec<*const libc::c_char> =
        argv.iter().map(|s| s.as_ptr()).chain(std::iter::once(std::ptr::null())).collect();
    let envp_ptrs: Vec<*const libc::c_char> =
        envp.iter().map(|s| s.as_ptr()).chain(std::iter::once(std::ptr::null())).collect();

    // SAFETY: path/argv/envp are valid null-terminated C strings.
    let rc = unsafe { libc::execve(path.as_ptr(), argv_ptrs.as_ptr(), envp_ptrs.as_ptr()) };
    // execve only returns on error.
    Err(anyhow::anyhow!("execve returned {rc}: {}", std::io::Error::last_os_error()))
}
