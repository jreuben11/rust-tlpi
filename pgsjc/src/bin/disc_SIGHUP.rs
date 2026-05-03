//! TLPI §34.4 — `SIGHUP` when foreground process group leader disconnects.
//!
//! Usage: `disc_SIGHUP {d|s}...`
//!
//! For each argument, forks a child. If the argument is `d`, the child moves
//! to a different process group. All processes loop on `pause()`.
//! Run with `exec disc_SIGHUP > sig.log 2>&1` in a terminal and close it.
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, Pid, fork, getpgrp, getpid, getsid, setpgid};
use rustix::stdio::stdin;
use rustix::termios::tcgetpgrp;

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    // SAFETY: getpid is async-signal-safe.
    let pid = unsafe { libc::getpid() };
    eprintln!("PID {pid}: caught signal {sig:2}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        eprintln!("Usage: {} {{d|s}}... [ > sig.log 2>&1 ]", args[0]);
        std::process::exit(1);
    }

    let parent_pid = getpid();
    println!("PID of parent process is:       {parent_pid}");

    match tcgetpgrp(stdin()) {
        Ok(pgid) => println!("Foreground process group ID is: {}", pgid.as_raw_nonzero()),
        Err(e) => println!("Foreground process group ID is: (error: {e})"),
    }

    for arg in args.iter().skip(1) {
        // SAFETY: single-threaded at this point; no mutexes held across fork.
        match unsafe { fork() }.expect("fork") {
            ForkResult::Parent { .. } => {}
            ForkResult::Child => {
                if arg == "d" {
                    setpgid(Pid::from_raw(0), Pid::from_raw(0)).expect("setpgid");
                }

                let sa = SigAction::new(
                    SigHandler::Handler(handler),
                    SaFlags::empty(),
                    SigSet::empty(),
                );
                // SAFETY: handler is a valid C-callable function.
                unsafe { sigaction(Signal::SIGHUP, &sa) }.expect("sigaction SIGHUP");
                break;
            }
        }
    }

    // All processes (parent and children) reach here.
    // SAFETY: alarm(2) is safe to call; no Rust-safe wrapper available.
    unsafe { libc::alarm(60) };

    let sid = getsid(None).expect("getsid");
    println!("PID={} PGID={} SID={}", getpid(), getpgrp(), sid);

    loop {
        // SAFETY: libc::pause() has no nix/rustix wrapper.
        unsafe { libc::pause() };
    }
}
