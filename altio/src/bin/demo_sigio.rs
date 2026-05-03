//! TLPI §63.3 — signal-driven I/O: `SIGIO`/`SIGPOLL` with `O_ASYNC` `[C]`.
//!
//! Sets stdin to cbreak mode, enables `SIGIO` notification via `O_ASYNC`.
//! Loops slowly; on each `SIGIO`, reads available bytes and prints them.
//! Press `#` to exit.
//!
//! Usage: `demo_sigio`  (requires an interactive terminal)
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::termios::{InputFlags, LocalFlags, SetArg, tcgetattr, tcsetattr};

static GOT_SIGIO: AtomicBool = AtomicBool::new(false);

extern "C" fn sigio_handler(_sig: libc::c_int) {
    GOT_SIGIO.store(true, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigio_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigio_handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGIO, &sa) }.context("sigaction")?;

    // Set stdin's owner to this process so it receives SIGIO.
    // SAFETY: F_SETOWN with a valid PID is always safe.
    let rc = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_SETOWN, std::process::id()) };
    if rc == -1 {
        return Err(std::io::Error::last_os_error()).context("fcntl F_SETOWN");
    }

    // Enable async I/O and non-blocking on stdin.
    // SAFETY: F_GETFL/F_SETFL are safe on any open fd.
    let flags = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_GETFL) };
    if flags == -1 {
        return Err(std::io::Error::last_os_error()).context("fcntl F_GETFL");
    }
    // SAFETY: same fd, valid flag combination.
    let rc = unsafe {
        libc::fcntl(
            libc::STDIN_FILENO,
            libc::F_SETFL,
            flags | libc::O_ASYNC | libc::O_NONBLOCK,
        )
    };
    if rc == -1 {
        return Err(std::io::Error::last_os_error()).context("fcntl F_SETFL");
    }

    // Save terminal settings and switch to cbreak mode.
    let orig = tcgetattr(std::io::stdin()).context("tcgetattr")?;
    let mut raw = orig.clone();
    raw.local_flags &= !(LocalFlags::ICANON | LocalFlags::ECHO);
    raw.input_flags &= !InputFlags::ICRNL;
    tcsetattr(std::io::stdin(), SetArg::TCSAFLUSH, &raw).context("tcsetattr")?;

    let mut done = false;
    let mut cnt = 0u64;

    while !done {
        // Slow loop iteration.
        for _ in 0..100_000_000u64 {
            std::hint::black_box(());
        }
        cnt += 1;

        if GOT_SIGIO.swap(false, Ordering::Relaxed) {
            let mut ch = [0u8; 1];
            loop {
                // SAFETY: STDIN_FILENO is always valid.
                let n = unsafe { libc::read(libc::STDIN_FILENO, ch.as_mut_ptr().cast(), 1) };
                if n <= 0 {
                    break;
                }
                println!("cnt={cnt}; read {}", ch[0] as char);
                if ch[0] == b'#' {
                    done = true;
                }
            }
        }
    }

    // Restore terminal.
    tcsetattr(std::io::stdin(), SetArg::TCSAFLUSH, &orig).context("tcsetattr restore")?;
    Ok(())
}
