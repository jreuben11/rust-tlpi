//! TLPI §36.1 exercise — `RUSAGE_CHILDREN` is only updated after `wait(2)`.
//!
//! Usage: `rusage_wait`
//!
//! Forks a child that burns 3 s of CPU, then signals the parent.
//! Parent prints `RUSAGE_CHILDREN` before and after `wait(2)`, showing that
//! resource usage is only transferred upon collection.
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

// i64 microsecond counts fit in f64 for practical CPU times (< 2^52 µs ≈ 4500 hours).
#[allow(clippy::cast_precision_loss)]
fn print_child_rusage(msg: &str) {
    let ru = getrusage(UsageWho::RUSAGE_CHILDREN).expect("getrusage");
    let user = ru.user_time().num_microseconds() as f64 / 1e6;
    let sys = ru.system_time().num_microseconds() as f64 / 1e6;
    println!("{msg}user CPU={user:.2} secs; system CPU={sys:.2} secs");
}

fn main() {
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(SIG, &sa) }.expect("sigaction");

    // Block SIG until sigsuspend so the child's signal isn't lost.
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
            // Wait for signal from child.
            SigSet::empty().suspend().ok();

            // Give the child a moment to actually exit.
            std::thread::sleep(std::time::Duration::from_secs(2));

            print_child_rusage("Before wait: ");
            wait().expect("wait");
            print_child_rusage("After wait:  ");
        }
    }
    println!("PID={}", getpid());
}
