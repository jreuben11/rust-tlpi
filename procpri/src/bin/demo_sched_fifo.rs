//! TLPI §35.3 exercise — `SCHED_FIFO` preemption demo.
//!
//! Usage: `demo_sched_fifo`  (must run as root or with `RLIMIT_RTPRIO` set)
//!
//! Creates two `SCHED_FIFO` processes on the same CPU. Each burns CPU in 0.25 s
//! increments, yielding every 1 s, and terminates after 3 s of CPU time.
//!
//! Requires `CAP_SYS_NICE` or appropriate `RLIMIT_RTPRIO`.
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
    // Pin all processes to CPU 1 so they run sequentially on a multi-CPU system.
    let mut cpuset = CpuSet::new();
    cpuset.set(1).expect("CpuSet::set");
    sched_setaffinity(Pid::from_raw(0), &cpuset).expect("sched_setaffinity");

    // Set a 50 s CPU time limit as a safety net for runaway RT processes.
    setrlimit(
        Resource::Cpu,
        Rlimit {
            current: Some(50),
            maximum: Some(50),
        },
    )
    .expect("setrlimit");

    // Switch to lowest SCHED_FIFO priority.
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
