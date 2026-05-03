//! TLPI §36.2 exercise — execute a command and print its resource usage.
//!
//! Usage: `rusage command [arg...]`
use std::ffi::CString;

use nix::sys::resource::{UsageWho, getrusage};
use nix::sys::time::TimeValLike as _;
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork};

// i64 microsecond counts fit in f64 for practical CPU times (< 2^52 µs ≈ 4500 hours).
#[allow(clippy::cast_precision_loss)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        eprintln!("Usage: {} command arg...", args[0]);
        std::process::exit(1);
    }

    let cmd = CString::new(args[1].as_str()).expect("CString");
    let cargs: Vec<CString> = args[1..]
        .iter()
        .map(|a| CString::new(a.as_str()).expect("CString"))
        .collect();
    let carg_refs: Vec<&std::ffi::CStr> = cargs.iter().map(CString::as_c_str).collect();

    // SAFETY: single-threaded at this point; no mutexes held across fork.
    match unsafe { fork() }.expect("fork") {
        ForkResult::Child => {
            nix::unistd::execvp(&cmd, &carg_refs).expect("execvp");
        }
        ForkResult::Parent { child } => {
            println!("Command PID: {child}");
            wait().expect("wait");

            let ru = getrusage(UsageWho::RUSAGE_CHILDREN).expect("getrusage");
            let user = ru.user_time().num_microseconds() as f64 / 1e6;
            let sys = ru.system_time().num_microseconds() as f64 / 1e6;
            println!();
            println!("\tCPU time (secs):         user={user:.3}; system={sys:.3}");
            println!("\tMax resident set size:   {}", ru.max_rss());
            println!("\tPage reclaims:           {}", ru.minor_page_faults());
            println!("\tPage faults:             {}", ru.major_page_faults());
            println!(
                "\tContext switches:        voluntary={}; involuntary={}",
                ru.voluntary_context_switches(),
                ru.involuntary_context_switches()
            );
        }
    }
}
