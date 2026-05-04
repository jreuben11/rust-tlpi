//! TLPI §19 (supplement) — Legacy directory notification via `fcntl(F_NOTIFY)`.
//!
//! `dnotify` is the predecessor to inotify, available since Linux 2.4. It
//! delivers `SIGIO` (or a chosen real-time signal via `F_SETSIG`) when a
//! watched directory changes. Unlike inotify, only directories can be watched
//! and one fd per directory must be kept open.
//!
//! Each argument is `dir[:events]` where events is a string of letters:
//!   a=access  d=delete  M=rename  m=modify  r=create  A=attrib
//! Default when omitted: all events.
//!
//! Usage: `dnotify dir[:events]...`  `[C]`
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};

// dnotify / F_SETSIG constants not exposed by libc 0.2 on x86_64.
const F_SETOWN: libc::c_int = 8;
const F_SETSIG: libc::c_int = 10;
const F_NOTIFY: libc::c_int = 1026;
const DN_ACCESS: libc::c_long = 0x0000_0001;
const DN_MODIFY: libc::c_long = 0x0000_0002;
const DN_CREATE: libc::c_long = 0x0000_0004;
const DN_DELETE: libc::c_long = 0x0000_0008;
const DN_RENAME: libc::c_long = 0x0000_0010;
const DN_ATTRIB: libc::c_long = 0x0000_0020;
const DN_MULTISHOT: libc::c_long = 0x8000_0000_u32 as libc::c_long;

static NOTIFIED: AtomicBool = AtomicBool::new(false);

extern "C" fn sigio_handler(_sig: libc::c_int) {
    // async-signal-safe store.
    NOTIFIED.store(true, Ordering::Relaxed);
}

fn events_from_chars(chars: &str) -> libc::c_long {
    let mut mask: libc::c_long = 0;
    for c in chars.chars() {
        mask |= match c {
            'a' => DN_ACCESS,
            'd' => DN_DELETE,
            'M' => DN_RENAME,
            'm' => DN_MODIFY,
            'r' => DN_CREATE,
            'A' => DN_ATTRIB,
            _ => {
                eprintln!("unknown event char '{c}' — ignored");
                0
            }
        };
    }
    // DN_MULTISHOT keeps the watch alive after the first event.
    mask | DN_MULTISHOT
}

fn main() -> Result<()> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.is_empty() {
        bail!("Usage: dnotify dir[:events]...");
    }

    // Install a plain SIGIO handler (non-SA_SIGINFO for portability).
    let sa = libc::sigaction {
        sa_sigaction: sigio_handler as *const () as usize,
        sa_mask: unsafe { std::mem::zeroed() },
        sa_flags: 0,
        sa_restorer: None,
    };
    if unsafe { libc::sigaction(libc::SIGIO, &raw const sa, std::ptr::null_mut()) } != 0 {
        bail!("sigaction: {}", std::io::Error::last_os_error());
    }

    let pid = unsafe { libc::getpid() };

    // Keep fds alive (open) so the kernel maintains the dnotify watches.
    let mut fds: Vec<(libc::c_int, String)> = Vec::new();

    for arg in &raw_args {
        let (dir, evchars) = arg.split_once(':').unwrap_or((arg, "amdMrA"));
        let cdir = std::ffi::CString::new(dir).context("CString")?;

        let fd = unsafe { libc::open(cdir.as_ptr(), libc::O_RDONLY) };
        if fd < 0 {
            bail!("open({dir}): {}", std::io::Error::last_os_error());
        }

        // Direct SIGIO to this process.
        if unsafe { libc::fcntl(fd, F_SETOWN, pid) } == -1 {
            bail!("F_SETOWN: {}", std::io::Error::last_os_error());
        }
        // Select SIGIO as the notification signal.
        if unsafe { libc::fcntl(fd, F_SETSIG, libc::SIGIO) } == -1 {
            bail!("F_SETSIG: {}", std::io::Error::last_os_error());
        }

        let events = events_from_chars(evchars);
        if unsafe { libc::fcntl(fd, F_NOTIFY, events) } == -1 {
            bail!("F_NOTIFY({evchars}): {}", std::io::Error::last_os_error());
        }
        println!("Watching {dir} (fd={fd}) for events '{evchars}'");
        fds.push((fd, dir.to_string()));
    }

    println!(
        "Watching {} directories. Waiting for events (press Ctrl-C to stop)…",
        fds.len()
    );
    loop {
        // Pause until SIGIO fires.
        unsafe { libc::pause() };
        if NOTIFIED.swap(false, Ordering::Relaxed) {
            println!("  directory change event received");
        }
    }
}
