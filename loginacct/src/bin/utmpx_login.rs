//! TLPI §40.3 — Write login/logout records to utmp and wtmp (`utmpx_login`).
//!
//! Demonstrates the steps required to update the utmp and wtmp files on
//! user login and logout.  Writes a `USER_PROCESS` record via `pututxline(3)`
//! and appends to wtmp via `updwtmpx(3)`, sleeps, then writes a `DEAD_PROCESS`
//! logout record.  Normally requires root privileges to update `/var/run/utmp`.
//!
//! Usage: `utmpx_login username [sleep-time]`
use std::ffi::CString;

use anyhow::{Context, Result};

// updwtmpx is not exposed by the libc crate for Linux/glibc; declare it manually.
unsafe extern "C" {
    fn updwtmpx(wtmpx_file: *const libc::c_char, utmpx: *const libc::utmpx);
}

const PATH_WTMP: &str = "/var/log/wtmp";

fn copy_str_to_buf(src: &str, dst: &mut [libc::c_char]) {
    let n = src.len().min(dst.len().saturating_sub(1));
    for (i, b) in src.bytes().take(n).enumerate() {
        dst[i] = b.cast_signed();
    }
    dst[n] = 0;
}

fn cchars_to_string(buf: &[libc::c_char]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    buf[..end]
        .iter()
        .map(|&c| c.cast_unsigned() as char)
        .collect()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        anyhow::bail!("Usage: {} username [sleep-time]", args[0]);
    }
    let username = &args[1];
    let sleep_secs: u64 = args
        .get(2)
        .map(|s| s.parse::<u64>())
        .transpose()
        .context("sleep-time must be a non-negative integer")?
        .unwrap_or(15);

    // SAFETY: zeroed memory is a valid initial state for utmpx.
    let mut ut: libc::utmpx = unsafe { std::mem::zeroed() };
    ut.ut_type = libc::USER_PROCESS;
    copy_str_to_buf(username, &mut ut.ut_user);

    // Stamp with current time; ut_tv.tv_sec is i32 on x86_64 Linux (2038-limited).
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    ut.ut_tv.tv_sec = i32::try_from(now).unwrap_or(i32::MAX);
    ut.ut_pid = unsafe { libc::getpid() };

    // Determine controlling terminal name to fill ut_line and ut_id.
    let devname_ptr = unsafe { libc::ttyname(libc::STDIN_FILENO) };
    if devname_ptr.is_null() {
        anyhow::bail!("ttyname: {}", std::io::Error::last_os_error());
    }
    // SAFETY: ttyname returns a static C string valid until the next call.
    let devname = unsafe { std::ffi::CStr::from_ptr(devname_ptr) }
        .to_str()
        .context("ttyname non-UTF8")?;
    if devname.len() <= 8 {
        anyhow::bail!("Terminal name too short: {devname}");
    }
    // Strip the "/dev/" prefix (5 chars) for ut_line; skip 8 chars for ut_id.
    copy_str_to_buf(&devname[5..], &mut ut.ut_line);
    copy_str_to_buf(&devname[8..], &mut ut.ut_id);

    println!("Creating login entries in utmp and wtmp");
    println!(
        "        using pid {}, line {}, id {}",
        ut.ut_pid,
        cchars_to_string(&ut.ut_line),
        cchars_to_string(&ut.ut_id),
    );

    unsafe { libc::setutxent() };
    // std::ptr::from_ref avoids the implicit-borrow-as-raw-pointer coercion.
    if unsafe { libc::pututxline(std::ptr::from_ref(&ut)) }.is_null() {
        anyhow::bail!("pututxline: {}", std::io::Error::last_os_error());
    }
    let wtmp = CString::new(PATH_WTMP).unwrap();
    // SAFETY: wtmp and ut are valid for the duration of this call.
    unsafe { updwtmpx(wtmp.as_ptr(), std::ptr::from_ref(&ut)) };

    std::thread::sleep(std::time::Duration::from_secs(sleep_secs));

    // Logout record: DEAD_PROCESS, blank username, updated timestamp.
    ut.ut_type = libc::DEAD_PROCESS;
    let now2 = unsafe { libc::time(std::ptr::null_mut()) };
    ut.ut_tv.tv_sec = i32::try_from(now2).unwrap_or(i32::MAX);
    ut.ut_user.fill(0);

    println!("Creating logout entries in utmp and wtmp");
    unsafe { libc::setutxent() };
    if unsafe { libc::pututxline(std::ptr::from_ref(&ut)) }.is_null() {
        anyhow::bail!("pututxline (logout): {}", std::io::Error::last_os_error());
    }
    // SAFETY: wtmp and ut are valid for the duration of this call.
    unsafe { updwtmpx(wtmp.as_ptr(), std::ptr::from_ref(&ut)) };

    unsafe { libc::endutxent() };
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copy_str_to_buf_truncates() {
        let mut buf = [0i8; 5];
        copy_str_to_buf("hello_world", &mut buf);
        assert_eq!(buf[4], 0);
        assert_eq!(buf[0], b'h'.cast_signed());
    }

    #[test]
    fn test_copy_str_to_buf_exact() {
        let mut buf = [0i8; 6];
        copy_str_to_buf("hello", &mut buf);
        assert_eq!(buf[0], b'h'.cast_signed());
        assert_eq!(buf[5], 0);
    }

    #[test]
    fn test_cchars_to_string_nul() {
        let buf: Vec<i8> = b"tty1\0\0".iter().map(|&b| b.cast_signed()).collect();
        assert_eq!(cchars_to_string(&buf), "tty1");
    }
}
