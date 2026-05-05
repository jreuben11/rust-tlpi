//! TLPI §40.2 — Display the contents of a utmp-style file (`dump_utmpx`).
//!
//! Iterates over all records in the specified utmpx file (default: `/var/run/utmp`)
//! using `getutxent(3)`, printing each record's type, PID, line, id, host,
//! exit status, session, IPv4 address, and timestamp.  Shows the full audit trail
//! of login/logout events stored in utmp and wtmp.
//!
//! Usage: `dump_utmpx [utmp-pathname]`
use std::ffi::CStr;
use std::net::Ipv4Addr;

use anyhow::Result;

const fn ut_type_name(t: libc::c_short) -> &'static str {
    match t {
        libc::EMPTY => "EMPTY",
        libc::RUN_LVL => "RUN_LVL",
        libc::BOOT_TIME => "BOOT_TIME",
        libc::NEW_TIME => "NEW_TIME",
        libc::OLD_TIME => "OLD_TIME",
        libc::INIT_PROCESS => "INIT_PR",
        libc::LOGIN_PROCESS => "LOGIN_PR",
        libc::USER_PROCESS => "USER_PR",
        libc::DEAD_PROCESS => "DEAD_PR",
        _ => "???",
    }
}

fn cchars_to_str(buf: &[libc::c_char]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let bytes: Vec<u8> = buf[..end].iter().map(|&c| c.cast_unsigned()).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn format_time(tv_sec: libc::time_t) -> String {
    let mut tbuf = [0i8; 26];
    // ctime_r writes to a caller-supplied 26-byte buffer; thread-safe, no static state.
    // SAFETY: tbuf is valid for 26 bytes; tv_sec is a valid time_t value.
    unsafe {
        let p = libc::ctime_r(std::ptr::addr_of!(tv_sec), tbuf.as_mut_ptr());
        if p.is_null() {
            return String::from("?");
        }
        CStr::from_ptr(p)
            .to_string_lossy()
            .trim_end_matches('\n')
            .to_owned()
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 {
        let path = std::ffi::CString::new(args[1].as_str())?;
        // utmpxname redirects subsequent getutxent calls to an alternate file.
        if unsafe { libc::utmpxname(path.as_ptr()) } == -1 {
            anyhow::bail!("utmpxname: {}", std::io::Error::last_os_error());
        }
    }

    unsafe { libc::setutxent() };

    println!(
        "{:<8} {:<9} (t) {:>5} {:<6} {:<5} {:<9} {:>3} {:>3} {:>8}  {:<15} date/time",
        "user", "type", "PID", "line", "id", "host", "trm", "ext", "session", "address"
    );

    // getutxent returns a pointer to a static buffer; NULL signals EOF.
    loop {
        let ut = unsafe { libc::getutxent() };
        if ut.is_null() {
            break;
        }
        let ut = unsafe { &*ut };

        let user = cchars_to_str(&ut.ut_user);
        let line = cchars_to_str(&ut.ut_line);
        let id = cchars_to_str(&ut.ut_id);
        let host = cchars_to_str(&ut.ut_host);

        // ut_addr_v6[0] holds the IPv4 address in network byte order.
        let addr = Ipv4Addr::from(u32::from_be(ut.ut_addr_v6[0].cast_unsigned()));

        let time_str = format_time(ut.ut_tv.tv_sec as libc::time_t);

        println!(
            "{:<8} {:<9} ({}) {:>5} {:<6} {:<5} {:<9} {:>3} {:>3} {:>8}  {:<15} {}",
            user,
            ut_type_name(ut.ut_type),
            ut.ut_type,
            ut.ut_pid,
            line,
            id,
            host,
            ut.ut_exit.e_termination,
            ut.ut_exit.e_exit,
            ut.ut_session,
            addr,
            time_str,
        );
    }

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
    fn test_ut_type_name_known() {
        assert_eq!(ut_type_name(libc::EMPTY), "EMPTY");
        assert_eq!(ut_type_name(libc::USER_PROCESS), "USER_PR");
        assert_eq!(ut_type_name(libc::DEAD_PROCESS), "DEAD_PR");
        assert_eq!(ut_type_name(libc::BOOT_TIME), "BOOT_TIME");
    }

    #[test]
    fn test_ut_type_name_unknown() {
        assert_eq!(ut_type_name(99), "???");
    }

    #[test]
    fn test_cchars_to_str_nul_terminated() {
        let mut buf = [0i8; 32];
        buf[0] = b'h'.cast_signed();
        buf[1] = b'i'.cast_signed();
        assert_eq!(cchars_to_str(&buf), "hi");
    }

    #[test]
    fn test_cchars_to_str_full_buf() {
        let buf: Vec<i8> = b"hello".iter().map(|&b| b.cast_signed()).collect();
        assert_eq!(cchars_to_str(&buf), "hello");
    }

    #[test]
    fn test_dump_utmpx_real_utmp() {
        // Merely checks that we don't crash when reading the real utmp file.
        if !std::path::Path::new("/var/run/utmp").exists() {
            return;
        }
        unsafe { libc::setutxent() };
        let _ut = unsafe { libc::getutxent() };
        unsafe { libc::endutxent() };
    }
}
