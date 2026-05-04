//! TLPI §35 supplementary — Set CPU affinity mask for a process.
//!
//! `sched_setaffinity(2)` takes a `cpu_set_t` bitmask; the thread will only be
//! scheduled on CPUs whose bit is set. The change takes effect at the next
//! scheduler tick; if the thread is currently running on a CPU that is no
//! longer in the new mask, it is migrated immediately. Setting affinity requires
//! `CAP_SYS_NICE` when targeting another process; a thread can always restrict
//! its own affinity. Bit N in `mask` corresponds to logical CPU N as enumerated
//! by `/sys/devices/system/cpu/`.
//!
//! Key syscall: `sched_setaffinity(2)`.
//!
//! Usage: `t_sched_setaffinity pid mask`
//! `mask` is a hex bitmask: bit N set means allow CPU N.
//! Example: `t_sched_setaffinity <pid> 0xe` allows CPUs 1,2,3.
use nix::sched::{CpuSet, sched_setaffinity};
use nix::unistd::Pid;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 || args[1] == "--help" {
        eprintln!("Usage: {} pid mask", args[0]);
        std::process::exit(1);
    }

    let pid = Pid::from_raw(args[1].parse().expect("pid"));
    let mask = u64::from_str_radix(args[2].trim_start_matches("0x"), 16).expect("mask");

    let mut cpuset = CpuSet::new();
    for cpu in 0..64usize {
        if mask & (1u64 << cpu) != 0 {
            cpuset.set(cpu).expect("CpuSet::set");
        }
    }

    sched_setaffinity(pid, &cpuset).expect("sched_setaffinity");
}
