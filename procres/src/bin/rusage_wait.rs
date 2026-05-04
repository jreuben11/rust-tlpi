//! TLPI §36.1 exercise — `RUSAGE_CHILDREN` is only updated after `wait(2)`.
//!
//! The Linux kernel accumulates child resource usage in the parent's task
//! struct only when the child is reaped by a `wait`-family call. Before
//! `wait(2)`, `getrusage(RUSAGE_CHILDREN)` returns zeros even if the child has
//! already exited. This binary makes the distinction observable: it forks a
//! child that burns `NSECS` seconds of CPU, waits for a signal from the child,
//! then prints resource usage before and after calling `wait(2)`.
//!
//! Key syscalls: `fork(2)`, `wait(2)`, `getrusage(2)`, `kill(2)`, `sigsuspend(2)`.
//!
//! Usage: `rusage_wait`
use nix::sys::resource::{UsageWho, getrusage};
use nix::sys::signal::{
    SaFlags, SigAction, SigHandler, SigSet, SigmaskHow, Signal, kill, sigaction, sigprocmask,
};
use nix::sys::time::TimeValLike as _;
use nix::sys::wait::wait;
use nix::unistd::{ForkResult, fork, getpid, getppid};

const SIG: Signal = Signal::SIGUSR1;
const NSECS: u64 = 3;

const extern "C" fn handler(_sig: libc::c_int) {
    // Interrupt sigsuspend; nothing else needed.
}

/// Format CPU times (µs) into a human-readable accounting line.
// i64 microsecond counts fit in f64 for practical CPU times (< 2^52 µs ≈ 4500 hours).
#[allow(clippy::cast_precision_loss)]
fn format_rusage(msg: &str, user_usecs: i64, sys_usecs: i64) -> String {
    let user = user_usecs as f64 / 1e6;
    let sys = sys_usecs as f64 / 1e6;
    format!("{msg}user CPU={user:.2} secs; system CPU={sys:.2} secs")
}

fn print_child_rusage(msg: &str) {
    let ru = getrusage(UsageWho::RUSAGE_CHILDREN).expect("getrusage");
    println!(
        "{}",
        format_rusage(
            msg,
            ru.user_time().num_microseconds(),
            ru.system_time().num_microseconds(),
        )
    );
}

fn main() {
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(SIG, &sa) }.expect("sigaction");

    // Block `SIG` before forking so the child cannot deliver it before the
    // parent reaches `sigsuspend`; without this block there is a race where
    // the signal arrives between `fork` and `sigsuspend` and is lost.
    let mut mask = SigSet::empty();
    mask.add(SIG);
    sigprocmask(SigmaskHow::SIG_BLOCK, Some(&mask), None).expect("sigprocmask");

    // SAFETY: single-threaded at this point; no mutexes held across fork.
    match unsafe { fork() }.expect("fork") {
        ForkResult::Child => {
            let start = std::time::Instant::now();
            // Burn NSECS seconds of CPU time (user time).
            while start.elapsed().as_secs() < NSECS {
                // spin
            }
            println!("Child terminating");
            // Signal parent that we're nearly done.
            kill(getppid(), SIG).expect("kill");
            // SAFETY: _exit avoids running atexit handlers in the child.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        ForkResult::Parent { .. } => {
            // `sigsuspend` atomically unblocks `SIG` and sleeps; when the child
            // sends the signal the handler runs and `sigsuspend` returns.
            SigSet::empty().suspend().ok();

            // Brief pause to let the child actually call `_exit`; the signal
            // arrives just before exit so a tiny window remains.
            std::thread::sleep(std::time::Duration::from_secs(2));

            // Before `wait(2)`: `RUSAGE_CHILDREN` is still zeroed because the
            // kernel has not yet transferred the child's accounting data.
            print_child_rusage("Before wait: ");
            // After `wait(2)`: the kernel moves the child's cpu/mem counters
            // into the parent's `RUSAGE_CHILDREN` accumulator atomically.
            wait().expect("wait");
            print_child_rusage("After wait:  ");
        }
    }
    println!("PID={}", getpid());
}

#[cfg(test)]
mod tests {
    use super::format_rusage;

    #[test]
    fn test_format_rusage_zeros() {
        let s = format_rusage("Before wait: ", 0, 0);
        assert_eq!(s, "Before wait: user CPU=0.00 secs; system CPU=0.00 secs");
    }

    #[test]
    fn test_format_rusage_one_second_each() {
        let s = format_rusage("After wait:  ", 1_000_000, 500_000);
        assert_eq!(s, "After wait:  user CPU=1.00 secs; system CPU=0.50 secs");
    }

    #[test]
    fn test_format_rusage_fractional_seconds() {
        let s = format_rusage("", 250_000, 750_000);
        assert_eq!(s, "user CPU=0.25 secs; system CPU=0.75 secs");
    }
}
