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

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        anyhow::bail!("Usage: {} <pid> <sig-num> <data-val>", args[0]);
    }

    let pid: libc::pid_t = args[1].parse().context("pid")?;
    let sig_num: libc::c_int = args[2].parse().context("sig-num")?;
    let data_val: libc::c_int = args[3].parse().context("data-val")?;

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

    println!("Sending signal {sig_num} with data {data_val} to PID {pid}");
    // SAFETY: rt_sigqueueinfo requires a valid pid, signal number, and siginfo_t.
    let ret = unsafe { libc::syscall(libc::SYS_rt_sigqueueinfo, pid, sig_num, &raw const si) };
    if ret != 0 {
        return Err(anyhow::anyhow!(
            "rt_sigqueueinfo: {}",
            std::io::Error::last_os_error()
        ));
    }
    println!("sigqueue succeeded");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
