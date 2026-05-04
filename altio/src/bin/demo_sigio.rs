//! TLPI §63.3 — signal-driven I/O: `SIGIO`/`SIGPOLL` with `O_ASYNC` `[C]`.
//!
//! Signal-driven I/O lets the kernel deliver `SIGIO` (a.k.a. `SIGPOLL`) whenever
//! data becomes available on an fd, instead of the process blocking or polling.
//! This requires three setup steps: (1) install a `SIGIO` handler, (2) set the fd's
//! owner (process or process group) with `F_SETOWN` so the kernel knows who to signal,
//! and (3) set `O_ASYNC` on the fd with `F_SETFL`. The program then does its own work
//! in a slow spin loop, only servicing input when the atomic flag set by the handler
//! fires. Because `O_NONBLOCK` is also set, reads in the handler drain without blocking.
//! Press `#` to exit.
//!
//! Usage: `demo_sigio`  (requires an interactive terminal)
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::sys::termios::{InputFlags, LocalFlags, SetArg, tcgetattr, tcsetattr};

// Written only from the async-signal context; read from the main loop.
// Relaxed ordering suffices because no other data needs to be synchronised with this flag.
static GOT_SIGIO: AtomicBool = AtomicBool::new(false);

extern "C" fn sigio_handler(_sig: libc::c_int) {
    // Only async-signal-safe operations allowed here; atomic store is safe.
    GOT_SIGIO.store(true, Ordering::Relaxed);
}

fn main() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigio_handler),
        // SA_RESTART makes slow syscalls restart automatically after SIGIO
        // instead of returning EINTR, keeping the main loop simpler.
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: sigio_handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGIO, &sa) }.context("sigaction")?;

    // F_SETOWN: tells the kernel which process (or process group if negative)
    // should receive SIGIO/SIGPOLL when the fd becomes ready. Without this the
    // signal is sent to an unspecified process and may be lost.
    // SAFETY: F_SETOWN with a valid PID is always safe.
    let rc = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_SETOWN, std::process::id()) };
    if rc == -1 {
        return Err(std::io::Error::last_os_error()).context("fcntl F_SETOWN");
    }

    // O_ASYNC enables signal-driven notification; O_NONBLOCK prevents the read
    // inside the signal handler from blocking if the buffer empties mid-drain.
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

    // Switch to cbreak (raw-ish) mode: disable line buffering (ICANON) and echo
    // so each keystroke is delivered immediately without waiting for Enter.
    // ICRNL disabled so CR is not translated to NL.
    let orig = tcgetattr(std::io::stdin()).context("tcgetattr")?;
    let mut raw = orig.clone();
    raw.local_flags &= !(LocalFlags::ICANON | LocalFlags::ECHO);
    raw.input_flags &= !InputFlags::ICRNL;
    tcsetattr(std::io::stdin(), SetArg::TCSAFLUSH, &raw).context("tcsetattr")?;

    let mut done = false;
    let mut cnt = 0u64;

    while !done {
        // The busy-wait here simulates the process doing its own work while
        // signal-driven I/O handles input asynchronously in the background.
        for _ in 0..100_000_000u64 {
            std::hint::black_box(());
        }
        cnt += 1;

        // swap(false) atomically reads the flag and clears it, avoiding a
        // TOCTOU race where a second SIGIO could arrive between check and clear.
        if GOT_SIGIO.swap(false, Ordering::Relaxed) {
            let mut ch = [0u8; 1];
            loop {
                // Drain all available bytes; O_NONBLOCK means read returns -1/EAGAIN
                // when the input buffer is empty rather than blocking.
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

    // Restore the terminal to its original state before exit so the shell is usable.
    tcsetattr(std::io::stdin(), SetArg::TCSAFLUSH, &orig).context("tcsetattr restore")?;
    Ok(())
}
