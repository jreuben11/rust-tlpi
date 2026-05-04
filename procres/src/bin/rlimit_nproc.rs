//! TLPI §36.3 — Experiment with `RLIMIT_NPROC`: fork until the limit is hit.
//!
//! `RLIMIT_NPROC` limits the total number of processes (threads) that the
//! calling user may own simultaneously. Once the soft limit is reached,
//! `fork(2)` returns `EAGAIN`. This binary lowers the limit, then forks in a
//! loop to show exactly how many children fit before the kernel refuses the
//! next fork. The limit applies per-UID across all processes belonging to
//! that user, so the actual failure count may be lower than expected if other
//! processes owned by the same UID are already running.
//!
//! Key syscalls: `setrlimit(2)`, `getrlimit(2)`, `fork(2)`.
//!
//! Usage: `rlimit_nproc soft-limit [hard-limit]`  (`i` = `RLIM_INFINITY`)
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
                // `EAGAIN` from `fork(2)` means `RLIMIT_NPROC` was hit; the
                // kernel refused to create another process for this UID.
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

#[cfg(test)]
mod tests {
    use rustix::process::{Resource, Rlimit, getrlimit};

    use super::{format_limit, parse_limit};

    #[test]
    fn test_parse_limit_infinity() {
        assert_eq!(parse_limit("i"), None);
    }

    #[test]
    fn test_parse_limit_numeric() {
        assert_eq!(parse_limit("42"), Some(42));
        assert_eq!(parse_limit("0"), Some(0));
    }

    #[test]
    fn test_format_limit_infinite() {
        let lim = Rlimit {
            current: None,
            maximum: None,
        };
        assert_eq!(format_limit(&lim), "soft=infinite");
    }

    #[test]
    fn test_format_limit_numeric() {
        let lim = Rlimit {
            current: Some(10),
            maximum: Some(10),
        };
        assert_eq!(format_limit(&lim), "soft=10");
    }

    #[test]
    fn test_format_limit_reflects_current_nproc() {
        // Smoke-test against the real limit: value must contain "soft=".
        let lim = getrlimit(Resource::Nproc);
        let s = format_limit(&lim);
        assert!(s.starts_with("soft="), "got: {s}");
    }
}
