//! TLPI §22.8 — Send a signal with an integer value via `sigqueue(3)` (`t_sigqueue`).
//!
//! `sigqueue(3)` extends `kill(2)` by attaching a `sigval` payload that the receiver
//! can read from `siginfo_t.si_value` via a `SA_SIGINFO` handler or `sigwaitinfo`.
//!
//! Neither rustix nor nix wrap `sigqueue(3)`.  This binary calls the underlying
//! `rt_sigqueueinfo(2)` syscall with a manually constructed `siginfo_t`.
//! The `sival_int` offset (20 bytes) is verified from `uapi/asm-generic/siginfo.h`.
//!
//! Usage: `t_sigqueue <pid> <sig-num> <data-val>`
use anyhow::{Context, Result};

/// Queue a signal with an integer payload to `pid` via `rt_sigqueueinfo(2)`.
fn sigqueue_int(pid: libc::pid_t, sig_num: libc::c_int, data_val: libc::c_int) -> Result<()> {
    let mut si: libc::siginfo_t = unsafe { std::mem::zeroed() };
    si.si_signo = sig_num;
    si.si_code = libc::SI_QUEUE;

    // siginfo_t layout (Linux, uapi/asm-generic/siginfo.h):
    //   si_signo(4) + si_errno(4) + si_code(4) + si_pid(4) + si_uid(4) + sival_int(4)
    //   => sival_int is at byte offset 20.
    // SAFETY: siginfo_t is 128 bytes; offset 20 is within bounds and 4-byte aligned.
    unsafe {
        std::ptr::write_unaligned(
            std::ptr::addr_of_mut!(si)
                .cast::<u8>()
                .add(20)
                .cast::<libc::c_int>(),
            data_val,
        );
    }

    // SAFETY: rt_sigqueueinfo requires a valid pid, signal number, and siginfo_t.
    let ret = unsafe { libc::syscall(libc::SYS_rt_sigqueueinfo, pid, sig_num, &raw const si) };
    if ret != 0 {
        return Err(anyhow::anyhow!(
            "rt_sigqueueinfo: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        anyhow::bail!("Usage: {} <pid> <sig-num> <data-val>", args[0]);
    }

    let pid: libc::pid_t = args[1].parse().context("pid")?;
    let sig_num: libc::c_int = args[2].parse().context("sig-num")?;
    let data_val: libc::c_int = args[3].parse().context("data-val")?;

    println!("Sending signal {sig_num} with data {data_val} to PID {pid}");
    sigqueue_int(pid, sig_num, data_val)?;
    println!("sigqueue succeeded");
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

    use serial_test::serial;

    use super::sigqueue_int;

    #[test]
    #[serial]
    fn test_sigqueue_int_delivers_to_self() {
        let received = Arc::new(AtomicBool::new(false));
        // SAFETY: flag write is async-signal-safe.
        unsafe {
            signal_hook::low_level::register(libc::SIGUSR2, {
                let flag = Arc::clone(&received);
                move || flag.store(true, Ordering::SeqCst)
            })
            .expect("register SIGUSR2");
        }

        let pid = std::process::id().cast_signed();
        sigqueue_int(pid, libc::SIGUSR2, 42).expect("sigqueue_int");
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(received.load(Ordering::SeqCst), "SIGUSR2 not received");
    }

    #[test]
    fn test_sigqueue_int_invalid_pid_is_error() {
        assert!(sigqueue_int(0x7FFF_FFFF, libc::SIGUSR2, 0).is_err());
    }
}
