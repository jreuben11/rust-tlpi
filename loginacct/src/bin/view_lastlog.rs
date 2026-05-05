//! TLPI §40.4 — Display last login times for named users (`view_lastlog`).
//!
//! Opens `/var/log/lastlog` and seeks to `uid * sizeof(Lastlog)` for each
//! username argument.  The lastlog file is a sparse indexed record file;
//! the record at offset `uid * sizeof(struct lastlog)` holds the most recent
//! login information for that user.
//!
//! On `x86_64` Linux, `lastlog.ll_time` is `int32_t` (not `time_t`/i64) due to
//! `__WORDSIZE_TIME64_COMPAT32 = 1` in glibc headers.
//!
//! Usage: `view_lastlog [username...]`
use std::ffi::{CStr, CString};
use std::io::{Read, Seek, SeekFrom};

use anyhow::{Context, Result};

const PATH_LASTLOG: &str = "/var/log/lastlog";

// Matches `struct lastlog` in <lastlog.h> on x86_64 Linux.
// ll_time is int32_t, not time_t, because __WORDSIZE_TIME64_COMPAT32=1.
#[repr(C)]
#[allow(clippy::struct_field_names)]
struct Lastlog {
    ll_time: i32,
    ll_line: [u8; 32],
    ll_host: [u8; 256],
}

fn nul_str(buf: &[u8]) -> &str {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    std::str::from_utf8(&buf[..end]).unwrap_or("")
}

fn format_time(tv_sec: libc::time_t) -> String {
    let mut tbuf = [0i8; 26];
    // ctime_r writes to a caller-supplied 26-byte buffer; thread-safe.
    // SAFETY: tbuf is 26 bytes; tv_sec is a valid time_t.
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
    if args.len() < 2 {
        anyhow::bail!("Usage: {} [username...]", args[0]);
    }

    let mut f =
        std::fs::File::open(PATH_LASTLOG).with_context(|| format!("open {PATH_LASTLOG}"))?;

    for username in &args[1..] {
        // Resolve username to UID using getpwnam.
        let cname = CString::new(username.as_str())?;
        // SAFETY: getpwnam returns a pointer to a static/thread-local buffer or NULL.
        let pw = unsafe { libc::getpwnam(cname.as_ptr()) };
        if pw.is_null() {
            println!("No such user: {username}");
            continue;
        }
        let uid = unsafe { (*pw).pw_uid };

        // u64::from avoids truncation-on-cast clippy lint.
        let offset = u64::from(uid) * std::mem::size_of::<Lastlog>() as u64;
        if f.seek(SeekFrom::Start(offset)).is_err() {
            println!("seek failed for {username}");
            continue;
        }

        // SAFETY: Lastlog is repr(C); fully initialised by the read below.
        let mut llog = std::mem::MaybeUninit::<Lastlog>::uninit();
        let slice = unsafe {
            std::slice::from_raw_parts_mut(
                llog.as_mut_ptr().cast::<u8>(),
                std::mem::size_of::<Lastlog>(),
            )
        };
        match f.read(slice) {
            Ok(n) if n == std::mem::size_of::<Lastlog>() => {}
            _ => {
                println!("read failed for {username}");
                continue;
            }
        }
        // SAFETY: we just fully initialised llog above.
        let llog = unsafe { llog.assume_init() };

        let time_str = format_time(llog.ll_time as libc::time_t);

        println!(
            "{:<8} {:<6} {:<20} {}",
            username,
            nul_str(&llog.ll_line),
            nul_str(&llog.ll_host),
            time_str,
        );
    }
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
    use std::mem;

    use super::*;

    #[test]
    fn test_lastlog_size() {
        // Verify our Lastlog struct has the expected size: 4 + 32 + 256 = 292.
        assert_eq!(mem::size_of::<Lastlog>(), 292);
    }

    #[test]
    fn test_nul_str_empty() {
        let buf = [0u8; 32];
        assert_eq!(nul_str(&buf), "");
    }

    #[test]
    fn test_nul_str_partial() {
        let mut buf = [0u8; 32];
        buf[0] = b'p';
        buf[1] = b't';
        buf[2] = b's';
        assert_eq!(nul_str(&buf), "pts");
    }

    #[test]
    fn test_nul_str_no_terminator() {
        let full = b"hello";
        assert_eq!(nul_str(full), "hello");
    }
}
