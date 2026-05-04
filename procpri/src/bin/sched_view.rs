//! TLPI §35.3 — Display scheduling policy and static priority for given PIDs.
//!
//! `sched_getscheduler(2)` returns the current policy constant for a thread.
//! `sched_getparam(2)` fills a `sched_param` struct with the static priority
//! (`sched_priority`), which is meaningful only for real-time policies
//! (`SCHED_FIFO`/`RR`); for `SCHED_OTHER` it is always 0. Use alongside
//! `sched_set` to verify policy changes, or run against any PID to inspect
//! its scheduling class.
//!
//! Key syscalls: `sched_getscheduler(2)`, `sched_getparam(2)`.
//!
//! Usage: `sched_view pid...`
use std::mem::MaybeUninit;

const fn policy_name(pol: libc::c_int) -> &'static str {
    match pol {
        libc::SCHED_OTHER => "OTHER",
        libc::SCHED_RR => "RR   ",
        libc::SCHED_FIFO => "FIFO ",
        libc::SCHED_BATCH => "BATCH",
        libc::SCHED_IDLE => "IDLE ",
        _ => "???  ",
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} pid...", args[0]);
        std::process::exit(1);
    }

    for arg in args.iter().skip(1) {
        let pid: libc::pid_t = arg.parse().expect("pid");

        // SAFETY: sched_getscheduler is safe; error indicated by -1 return.
        let pol = unsafe { libc::sched_getscheduler(pid) };
        if pol == -1 {
            eprintln!(
                "sched_getscheduler({pid}): {}",
                std::io::Error::last_os_error()
            );
            continue;
        }

        let mut sp = MaybeUninit::<libc::sched_param>::uninit();
        // SAFETY: sp is valid memory; sched_getparam fills it on success.
        let rc = unsafe { libc::sched_getparam(pid, sp.as_mut_ptr()) };
        if rc == -1 {
            eprintln!("sched_getparam({pid}): {}", std::io::Error::last_os_error());
            continue;
        }
        // SAFETY: sched_getparam returned 0, so sp is fully initialised.
        let sp = unsafe { sp.assume_init() };

        println!("{arg}: {} {:2}", policy_name(pol), sp.sched_priority);
    }
}
