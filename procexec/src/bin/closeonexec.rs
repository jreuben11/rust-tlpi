//! TLPI §27.4 — `O_CLOEXEC`: file descriptor closed on `execve`.
//!
//! Opens a file with and without `O_CLOEXEC`, then execs `/bin/ls /proc/self/fd`
//! to show which fds survived the exec.
use anyhow::{Context, Result};
use rustix::fs::{Mode, OFlags, open};
use std::os::fd::AsRawFd as _;

fn main() -> Result<()> {
    let inherited =
        open("/dev/null", OFlags::RDONLY, Mode::empty()).context("open without O_CLOEXEC")?;

    let cloexec_fd = open("/dev/null", OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())
        .context("open with O_CLOEXEC")?;

    println!("inherited={} cloexec={}", inherited.as_raw_fd(), cloexec_fd.as_raw_fd());
    println!("(O_CLOEXEC fd will be closed after exec; fd_keep will survive)");

    let ls_path = std::ffi::CString::new("/bin/ls").unwrap();
    let prog = std::ffi::CString::new("ls").unwrap();
    let fd_dir = std::ffi::CString::new("/proc/self/fd").unwrap();
    let argv: [*const libc::c_char; 3] = [prog.as_ptr(), fd_dir.as_ptr(), std::ptr::null()];
    let envp: [*const libc::c_char; 1] = [std::ptr::null()];
    // SAFETY: ls_path/argv/envp are valid null-terminated C strings.
    unsafe { libc::execve(ls_path.as_ptr(), argv.as_ptr(), envp.as_ptr()) };
    Err(anyhow::anyhow!("execve: {}", std::io::Error::last_os_error()))
}
