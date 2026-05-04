//! TLPI §35 supplementary — Display CPU affinity mask for a process.
//!
//! CPU affinity controls which CPUs a thread may be scheduled on. The kernel
//! maintains a bitmask per thread (struct `cpumask`) set via
//! `sched_setaffinity(2)` and read via `sched_getaffinity(2)`. Restricting
//! affinity to a subset of CPUs is used to reduce cache thrashing, to isolate
//! real-time threads on dedicated cores, or to benchmark single-core behavior.
//! PID 0 means the calling process. `nix` wraps the kernel's `cpu_set_t` as
//! `CpuSet` with a safe bit-level API.
//!
//! Key syscall: `sched_getaffinity(2)`.
//!
//! Usage: `t_sched_getaffinity pid`
use nix::sched::{CpuSet, sched_getaffinity};
use nix::unistd::Pid;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 || args[1] == "--help" {
        eprintln!("Usage: {} pid", args[0]);
        std::process::exit(1);
    }

    let pid = Pid::from_raw(args[1].parse().expect("pid"));
    let cpuset = sched_getaffinity(pid).expect("sched_getaffinity");

    print!("CPUs:");
    for cpu in 0..CpuSet::count() {
        if cpuset.is_set(cpu).unwrap_or(false) {
            print!(" {cpu}");
        }
    }
    println!();
}
