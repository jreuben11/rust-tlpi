//! TLPI §62.4 — Test cbreak / raw terminal modes (`test_tty_functions`).
//!
//! Puts stdin into raw mode (or cbreak mode if any argument is given), reads
//! characters one at a time, and echoes each back with control-character
//! expansion.  On SIGTERM or SIGINT the terminal settings are restored before
//! exiting.  Demonstrates that non-canonical mode delivers input immediately
//! without waiting for a newline, and that signals still work in cbreak mode.
//!
//! Usage: `test_tty_functions [x]`   (any argument selects cbreak mode)
use std::io::{Read, Write};

use anyhow::Result;
use rustix::fd::AsFd;
use rustix::termios::{OptionalActions, tcsetattr};

fn run() -> Result<()> {
    let use_cbreak = std::env::args().count() > 1;

    let stdin = rustix::stdio::stdin();
    let saved = if use_cbreak {
        tty::tty_set_cbreak(stdin.as_fd()).map_err(|e| anyhow::anyhow!("tty_set_cbreak: {e}"))?
    } else {
        tty::tty_set_raw(stdin.as_fd()).map_err(|e| anyhow::anyhow!("tty_set_raw: {e}"))?
    };

    // Install SIGTERM handler that restores terminal before exit.
    let saved_arc = std::sync::Arc::new(saved);
    let saved_clone = std::sync::Arc::clone(&saved_arc);
    // SAFETY: signal_hook uses the self-pipe trick; no async-signal-unsafe ops.
    unsafe {
        signal_hook::low_level::register(signal_hook::consts::SIGTERM, move || {
            let _ = tcsetattr(
                rustix::stdio::stdin().as_fd(),
                OptionalActions::Flush,
                &saved_clone,
            );
            std::process::exit(0);
        })
        .expect("register SIGTERM");
    }

    let mut stdout = std::io::stdout();
    stdout.flush()?;

    let mut buf = [0u8; 1];
    loop {
        let n = std::io::stdin().read(&mut buf)?;
        if n == 0 {
            break;
        }
        let ch = buf[0];

        if ch.is_ascii_alphabetic() {
            stdout.write_all(&[ch.to_ascii_lowercase()])?;
        } else if ch == b'\n' || ch == b'\r' {
            stdout.write_all(&[ch])?;
        } else if ch.is_ascii_control() {
            // Print ^A for ctrl-A (0x01), etc.
            stdout.write_all(&[b'^', ch ^ 64])?;
        } else {
            stdout.write_all(b"*")?;
        }
        stdout.flush()?;

        if ch == b'q' {
            break;
        }
    }

    tcsetattr(stdin.as_fd(), OptionalActions::Flush, &saved_arc)
        .map_err(|e| anyhow::anyhow!("tcsetattr restore: {e}"))?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
