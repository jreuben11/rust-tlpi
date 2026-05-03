//! TLPI §35 supplementary — set CPU affinity mask for a process.
//!
//! Usage: `t_sched_setaffinity pid mask`
//!
//! `mask` is an integer bitmask: bit N set means allow CPU N.
//! Example: `t_sched_setaffinity <pid> 0xe` allows CPUs 1,2,3 on a 4-CPU system.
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
