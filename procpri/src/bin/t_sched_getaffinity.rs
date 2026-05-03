//! TLPI §35 supplementary — display CPU affinity mask for a process.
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
