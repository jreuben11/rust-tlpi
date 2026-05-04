//! TLPI §36.2 — Display all process resource limits via `getrlimit(2)`.
//!
//! Every process has two limits for each resource: the *soft* limit (enforced
//! by the kernel; the process may not exceed it) and the *hard* limit (the
//! ceiling for the soft limit; only `CAP_SYS_RESOURCE` can raise it above the
//! current hard limit). `RLIM_INFINITY` means no limit. Resource limits are
//! inherited across `fork(2)` and `execve(2)`. Compare these values against
//! `/proc/self/limits` which shows the same information in text form.
//!
//! Key syscall: `getrlimit(2)`.
//!
//! Usage: `print_rlimit`
use rustix::process::{Resource, getrlimit};

fn print_limit(label: &str, resource: Resource) {
    let lim = getrlimit(resource);
    let soft = lim
        .current
        .map_or_else(|| "infinite".to_string(), |v| v.to_string());
    let hard = lim
        .maximum
        .map_or_else(|| "infinite".to_string(), |v| v.to_string());
    println!("{label} soft={soft}; hard={hard}");
}

fn main() {
    print_limit("RLIMIT_AS:         ", Resource::As);
    print_limit("RLIMIT_CORE:       ", Resource::Core);
    print_limit("RLIMIT_CPU:        ", Resource::Cpu);
    print_limit("RLIMIT_DATA:       ", Resource::Data);
    print_limit("RLIMIT_FSIZE:      ", Resource::Fsize);
    print_limit("RLIMIT_LOCKS:      ", Resource::Locks);
    print_limit("RLIMIT_MEMLOCK:    ", Resource::Memlock);
    print_limit("RLIMIT_MSGQUEUE:   ", Resource::Msgqueue);
    print_limit("RLIMIT_NICE:       ", Resource::Nice);
    print_limit("RLIMIT_NOFILE:     ", Resource::Nofile);
    print_limit("RLIMIT_NPROC:      ", Resource::Nproc);
    print_limit("RLIMIT_RSS:        ", Resource::Rss);
    print_limit("RLIMIT_RTPRIO:     ", Resource::Rtprio);
    print_limit("RLIMIT_SIGPENDING: ", Resource::Sigpending);
    print_limit("RLIMIT_STACK:      ", Resource::Stack);
}
