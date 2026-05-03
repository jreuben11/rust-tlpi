//! TLPI §8.4 — Thread-safe `getpwnam_r(3)`.
//!
//! Usage: `t_getpwnam_r username`
use anyhow::{Context, Result};
use std::ffi::CString;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 2, "Usage: {} username", args[0]);

    let cname = CString::new(args[1].as_str()).context("invalid username")?;
    let buf_size_raw = unsafe { libc::sysconf(libc::_SC_GETPW_R_SIZE_MAX) };
    let buf_size =
        if buf_size_raw == -1 { 16_384 } else { usize::try_from(buf_size_raw).unwrap_or(16_384) };
    let mut buf = vec![0u8; buf_size];
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::passwd = std::ptr::null_mut();

    // SAFETY: buf is large enough; all pointers are valid.
    let rc = unsafe {
        libc::getpwnam_r(
            cname.as_ptr(),
            &raw mut pwd,
            buf.as_mut_ptr().cast(),
            buf_size,
            &raw mut result,
        )
    };
    anyhow::ensure!(rc == 0, "getpwnam_r: {}", std::io::Error::from_raw_os_error(rc));

    if result.is_null() {
        println!("User '{}' not found", args[1]);
    } else {
        let name = unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) }.to_string_lossy();
        let shell = unsafe { std::ffi::CStr::from_ptr(pwd.pw_shell) }.to_string_lossy();
        let dir = unsafe { std::ffi::CStr::from_ptr(pwd.pw_dir) }.to_string_lossy();
        println!("name={name}  uid={}  gid={}  dir={dir}  shell={shell}",
            pwd.pw_uid, pwd.pw_gid);
    }
    Ok(())
}
