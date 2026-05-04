//! TLPI §34.3 — `SIGHUP` delivery when the controlling terminal is closed.
//!
//! When the session leader exits or the terminal emulator closes, the kernel sends
//! `SIGHUP` to every process in the session's *foreground* process group. Processes
//! in background groups that are members of the same session do NOT receive it by
//! default — unless they are orphaned stopped groups (§34.7).
//! This program forks one child and optionally moves the child into a new process
//! group (`setpgid(2)`) to demonstrate that the group boundary isolates SIGHUP delivery.
//!
//! Usage: `catch_SIGHUP [x]`   (any argument causes the child to move to a new group)
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, Pid, alarm, fork, getpgrp, getpid, getppid, getsid, pause, setpgid};

// Installing an empty handler (rather than SIG_IGN) allows SIGHUP to be caught
// and unblocked by pause(2), while preventing the default action (process termination).
const extern "C" fn handler(_sig: libc::c_int) {
    // Empty handler so SIGHUP is caught rather than terminating the process.
}

fn main() {
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGHUP, &sa) }.expect("sigaction SIGHUP");

    // Fork before setpgid so parent and child share the same controlling terminal initially.
    // SAFETY: single-threaded at this point; no mutexes held across fork.
    let is_child = matches!(unsafe { fork() }.expect("fork"), ForkResult::Child);

    if is_child && std::env::args().count() > 1 {
        // setpgid(0,0) moves this process into a new group with pgid == its own pid.
        // A process in a different group from the terminal's foreground group will NOT
        // receive SIGHUP when the terminal closes — this is the key observation.
        setpgid(Pid::from_raw(0), Pid::from_raw(0)).expect("setpgid");
    }

    let sid = getsid(None).expect("getsid");
    println!(
        "PID={}; PPID={}; PGID={}; SID={}",
        getpid(),
        getppid(),
        getpgrp(),
        sid
    );

    // Arms a 60-second countdown; if the terminal never sends SIGHUP the process exits cleanly.
    alarm::set(60);

    loop {
        // pause(2) suspends until any signal is delivered; always returns with EINTR.
        pause();
        println!("{}: caught SIGHUP", getpid());
    }
}
