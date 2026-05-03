//! TLPI §34.3 — `SIGHUP` on controlling-terminal loss.
//!
//! Usage: `catch_SIGHUP [x]`
//!
//! With any argument: child moves to a new process group before looping.
//! Run in a terminal session and close the terminal to observe which
//! processes receive SIGHUP.
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, Pid, fork, getpgrp, getpid, getppid, getsid, setpgid};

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

    // SAFETY: single-threaded at this point; no mutexes held across fork.
    let is_child = matches!(unsafe { fork() }.expect("fork"), ForkResult::Child);

    if is_child && std::env::args().count() > 1 {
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

    // SAFETY: alarm(2) is safe to call; no Rust-safe wrapper available.
    unsafe { libc::alarm(60) };

    loop {
        // SAFETY: libc::pause() has no nix/rustix wrapper.
        unsafe { libc::pause() };
        println!("{}: caught SIGHUP", getpid());
    }
}
