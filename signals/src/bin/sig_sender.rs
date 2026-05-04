//! TLPI §20.5 — Send signals to another process in a tight loop (`sig_sender`).
//!
//! Sends `num-sigs` signals of the given signal number to `pid` as fast as
//! possible, then sends `SIGTERM` to tell the receiver we are done.
//! Pair with `sig_receiver` to measure signal delivery and queueing.
//!
//! Usage: `sig_sender <pid> <num-sigs> <sig-num>`
use anyhow::{Context, Result};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;

/// Send `count` copies of `signal` to `pid`, then send `SIGTERM`.
fn send_signals(pid: Pid, signal: Signal, count: u32) -> Result<()> {
    for _ in 0..count {
        kill(pid, signal).map_err(|e| anyhow::anyhow!("kill: {e}"))?;
    }
    kill(pid, Signal::SIGTERM).map_err(|e| anyhow::anyhow!("kill SIGTERM: {e}"))?;
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        anyhow::bail!("Usage: {} <pid> <num-sigs> <sig-num>", args[0]);
    }

    let pid: i32 = args[1].parse().context("pid")?;
    let num_sigs: u32 = args[2].parse().context("num-sigs")?;
    let sig_num: i32 = args[3].parse().context("sig-num")?;

    let pid = Pid::from_raw(pid);
    let signal =
        Signal::try_from(sig_num).map_err(|_| anyhow::anyhow!("invalid signal {sig_num}"))?;

    println!("Sending {num_sigs} x {signal} to PID {pid}...");
    send_signals(pid, signal, num_sigs)?;
    println!("Done. Sent SIGTERM.");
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
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use nix::sys::signal::Signal;
    use nix::unistd::Pid;
    use serial_test::serial;

    use super::send_signals;

    #[test]
    #[serial]
    fn test_send_signals_delivers_to_self() {
        let received = Arc::new(AtomicBool::new(false));
        // SAFETY: registering a flag handler for SIGUSR1 in a test is safe;
        // the flag is an atomic bool, which is async-signal-safe to write.
        unsafe {
            signal_hook::low_level::register(libc::SIGUSR1, {
                let flag = Arc::clone(&received);
                move || flag.store(true, Ordering::SeqCst)
            })
            .expect("register SIGUSR1");
        }
        // Also register SIGTERM so it doesn't terminate the test process.
        unsafe {
            signal_hook::low_level::register(libc::SIGTERM, || {}).expect("register SIGTERM");
        }

        let pid = Pid::from_raw(std::process::id().cast_signed());
        send_signals(pid, Signal::SIGUSR1, 1).expect("send_signals");
        // Give the signal handler a moment to run.
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(received.load(Ordering::SeqCst), "SIGUSR1 not received");
    }

    #[test]
    fn test_send_signals_invalid_pid_is_error() {
        // PID 0x7FFF_FFFF is unreachable; kill should return ESRCH.
        let pid = Pid::from_raw(0x7FFF_FFFF);
        assert!(send_signals(pid, Signal::SIGUSR1, 1).is_err());
    }
}
