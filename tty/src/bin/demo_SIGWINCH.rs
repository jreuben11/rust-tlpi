//! TLPI §62.5 — Detect terminal resize via `SIGWINCH` (`demo_SIGWINCH`).
//!
//! Installs a `SIGWINCH` signal handler and blocks in a loop.  Each time the
//! terminal window is resized the kernel delivers `SIGWINCH`; the program
//! wakes from `pause(2)` and uses `tcgetwinsize(2)` (the `TIOCGWINSZ` ioctl)
//! to read the new dimensions and print them.
//!
//! Usage: `demo_SIGWINCH`   (resize your terminal window to trigger output)
use anyhow::Result;
use rustix::fd::AsFd;
use rustix::termios::tcgetwinsize;

fn run() -> Result<()> {
    // Register a no-op SIGWINCH handler so that pause() wakes on the signal.
    // signal_hook uses the self-pipe trick, which is async-signal-safe.
    let mut signals = signal_hook::iterator::Signals::new([signal_hook::consts::SIGWINCH])
        .map_err(|e| anyhow::anyhow!("Signals::new: {e}"))?;

    println!("Resize the terminal window to see dimension changes. Press Ctrl-C to quit.");

    let stdin = rustix::stdio::stdin();
    for _sig in &mut signals {
        let ws = tcgetwinsize(stdin.as_fd()).map_err(|e| anyhow::anyhow!("tcgetwinsize: {e}"))?;
        println!(
            "Caught SIGWINCH, new window size: {} rows × {} columns",
            ws.ws_row, ws.ws_col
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
