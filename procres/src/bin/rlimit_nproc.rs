//! TLPI §36.3 — experiment with `RLIMIT_NPROC`: fork until the limit is hit.
//!
//! Usage: `rlimit_nproc soft-limit [hard-limit]`
//!
//! `i` as limit value means `RLIM_INFINITY`.
use nix::unistd::{ForkResult, fork};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

fn format_limit(lim: &Rlimit) -> String {
    lim.current
        .map_or_else(|| "soft=infinite".to_string(), |v| format!("soft={v}"))
}

fn parse_limit(s: &str) -> Option<u64> {
    if s == "i" {
        None
    } else {
        Some(s.parse().expect("limit"))
    }
}

fn print_rlimit(msg: &str, resource: Resource) {
    let lim = getrlimit(resource);
    let soft = lim
        .current
        .map_or_else(|| "infinite".to_string(), |v| v.to_string());
    let hard = lim
        .maximum
        .map_or_else(|| "infinite".to_string(), |v| v.to_string());
    println!("{msg} soft={soft}; hard={hard}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args.len() > 3 || args[1] == "--help" {
        eprintln!("Usage: {} soft-limit [hard-limit]", args[0]);
        std::process::exit(1);
    }

    print_rlimit("Initial maximum process limits: ", Resource::Nproc);

    let soft = parse_limit(&args[1]);
    let hard = if args.len() == 2 {
        soft
    } else {
        parse_limit(&args[2])
    };
    setrlimit(
        Resource::Nproc,
        Rlimit {
            current: soft,
            maximum: hard,
        },
    )
    .expect("setrlimit");

    let lim = getrlimit(Resource::Nproc);
    println!("New maximum process limits:     {}", format_limit(&lim));

    let mut j = 0u32;
    loop {
        j += 1;
        // SAFETY: single-threaded at this point; no mutexes held across fork.
        match unsafe { fork() } {
            Err(e) => {
                eprintln!("fork (child {j}): {e}");
                break;
            }
            Ok(ForkResult::Child) => {
                // SAFETY: _exit avoids running atexit handlers in children.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
            Ok(ForkResult::Parent { child }) => {
                println!("Child {j} (PID={child}) started");
            }
        }
    }
}
