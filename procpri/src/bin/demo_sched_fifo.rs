//! TLPI §35.3 exercise — `SCHED_FIFO` real-time scheduler preemption demo.
//!
//! `SCHED_FIFO` is one of Linux's real-time scheduling policies. A `SCHED_FIFO`
//! thread runs until it blocks, calls `sched_yield(2)`, or is preempted by a
//! higher-priority real-time thread. Two equal-priority `SCHED_FIFO` processes
//! on the same CPU demonstrate pure FIFO ordering: the first to run continues
//! until it voluntarily yields, then the other gets the CPU. Both are pinned
//! to the same CPU via `sched_setaffinity(2)` so the demo works on SMP systems.
//! Requires `CAP_SYS_NICE` or `RLIMIT_RTPRIO > 0`.
//!
//! Key syscalls: `sched_setscheduler(2)`, `sched_setaffinity(2)`, `sched_yield(2)`.
//!
//! Usage: `demo_sched_fifo`  (must run as root or with `RLIMIT_RTPRIO` set)
use std::mem::MaybeUninit;

use nix::sched::{CpuSet, sched_setaffinity};
use nix::unistd::{ForkResult, Pid, fork};
use rustix::process::{Resource, Rlimit, setrlimit};

const CSEC_STEP: i64 = 25; // CPU centiseconds between status messages.

fn cpu_centisecs() -> i64 {
    let mut tms = MaybeUninit::<libc::tms>::uninit();
    // SAFETY: tms is valid memory; times(2) fills it on success.
    let ticks = unsafe { libc::times(tms.as_mut_ptr()) };
    // times(2) returns (clock_t)-1 on error; !0 == -1 for i64.
    assert!(ticks != !0, "times: {}", std::io::Error::last_os_error());
    // SAFETY: times returned a valid value, so tms is initialised.
    let tms = unsafe { tms.assume_init() };
    // SAFETY: _SC_CLK_TCK is a valid sysconf name.
    let clk_tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    (tms.tms_utime + tms.tms_stime) * 100 / clk_tck
}

// cs values are in 0..=300 range, well within f64's precision.
#[allow(clippy::cast_precision_loss)]
fn use_cpu(label: &str) {
    let pid = unsafe { libc::getpid() };
    let mut prev_step = 0i64;
    let mut prev_sec = 0i64;

    loop {
        let cs = cpu_centisecs();

        if cs >= prev_step + CSEC_STEP {
            prev_step += CSEC_STEP;
            println!("{label} (PID {pid}) cpu={:.2}", cs as f64 / 100.0);
        }

        if cs > 300 {
            break; // Terminate after 3 seconds of CPU.
        }

        if cs >= prev_sec + 100 {
            prev_sec = cs;
            // SAFETY: sched_yield is always safe to call.
            unsafe { libc::sched_yield() };
        }
    }
}

fn main() {
    // Both processes must be on the same CPU; otherwise they run in parallel on
    // different cores and the FIFO ordering is not visible.
    let mut cpuset = CpuSet::new();
    cpuset.set(1).expect("CpuSet::set");
    sched_setaffinity(Pid::from_raw(0), &cpuset).expect("sched_setaffinity");

    // `RLIMIT_CPU` provides a hard wall-clock kill in case the RT loop spins
    // indefinitely (e.g., if affinity is overridden by the kernel).
    setrlimit(
        Resource::Cpu,
        Rlimit {
            current: Some(50),
            maximum: Some(50),
        },
    )
    .expect("setrlimit");

    // `SCHED_FIFO` priority range is 1..=99 on Linux; using the minimum (1)
    // ensures we do not starve other RT processes at higher priorities.
    // SAFETY: sched_get_priority_min is always safe to call.
    let min_prio = unsafe { libc::sched_get_priority_min(libc::SCHED_FIFO) };
    if min_prio == -1 {
        eprintln!(
            "sched_get_priority_min: {}",
            std::io::Error::last_os_error()
        );
        std::process::exit(1);
    }
    let sp = libc::sched_param {
        sched_priority: min_prio,
    };
    // SAFETY: sp is fully initialised; sched_setscheduler is safe to call.
    let rc = unsafe { libc::sched_setscheduler(0, libc::SCHED_FIFO, &raw const sp) };
    if rc == -1 {
        eprintln!("sched_setscheduler: {}", std::io::Error::last_os_error());
        std::process::exit(1);
    }

    // SAFETY: single-threaded at this point; no mutexes held across fork.
    match unsafe { fork() }.expect("fork") {
        ForkResult::Child => use_cpu("child "),
        ForkResult::Parent { .. } => use_cpu("parent"),
    }
}

#[cfg(test)]
mod tests {
    use super::cpu_centisecs;

    #[test]
    fn test_cpu_centisecs_is_non_negative() {
        // cpu_centisecs() calls times(2) which always succeeds in normal conditions.
        let cs = cpu_centisecs();
        assert!(cs >= 0, "cpu_centisecs should be non-negative, got {cs}");
    }

    #[test]
    fn test_cpu_centisecs_monotone() {
        // Two successive calls should be non-decreasing.
        let a = cpu_centisecs();
        let b = cpu_centisecs();
        assert!(
            b >= a,
            "cpu_centisecs should be monotonically non-decreasing"
        );
    }

    #[test]
    fn test_sched_setscheduler_fifo_requires_cap() {
        use caps::{CapSet, Capability};
        use nix::sched::{CpuSet, sched_setaffinity};
        use nix::unistd::Pid;

        let has_cap =
            caps::has_cap(None, CapSet::Effective, Capability::CAP_SYS_NICE).unwrap_or(false);

        // Pin to CPU 0 first (does not need privilege).
        let mut cpuset = CpuSet::new();
        cpuset.set(0).unwrap();
        sched_setaffinity(Pid::from_raw(0), &cpuset).unwrap();

        // SAFETY: sched_get_priority_min is always safe to call.
        let min_prio = unsafe { libc::sched_get_priority_min(libc::SCHED_FIFO) };
        assert!(
            min_prio >= 1,
            "SCHED_FIFO min priority should be at least 1"
        );

        let sp = libc::sched_param {
            sched_priority: min_prio,
        };
        // SAFETY: sp is fully initialised.
        let rc = unsafe { libc::sched_setscheduler(0, libc::SCHED_FIFO, &raw const sp) };

        if has_cap {
            assert_eq!(rc, 0, "sched_setscheduler should succeed with CAP_SYS_NICE");
            // Restore to SCHED_OTHER so the test process isn't left as an RT process.
            let sp_other = libc::sched_param { sched_priority: 0 };
            // SAFETY: sp_other is fully initialised.
            unsafe { libc::sched_setscheduler(0, libc::SCHED_OTHER, &raw const sp_other) };
        } else {
            assert_eq!(rc, -1, "expected EPERM without CAP_SYS_NICE");
        }
    }
}
