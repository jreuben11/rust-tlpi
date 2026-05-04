//! TLPI §34.4 — `SIGHUP` delivery when the foreground process group leader disconnects.
//!
//! When a process that is a session leader AND has a controlling terminal exits, the kernel
//! sends `SIGHUP` + `SIGCONT` to all processes in the session's foreground process group.
//! Children that called `setpgid(0,0)` (arg `d`) moved to a different group and therefore
//! do NOT receive SIGHUP — illustrating the session/group boundary rules for signal delivery.
//! Children with arg `s` stay in the same group as the parent (the foreground group) and
//! will receive SIGHUP when the session leader exits.
//! Use `exec disc_SIGHUP > sig.log 2>&1` in a shell to make it the session leader.
//!
//! Usage: `disc_SIGHUP {d|s}... [> sig.log 2>&1]`
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, Pid, alarm, fork, getpgrp, getpid, getsid, pause, setpgid};
use rustix::stdio::stdin;
use rustix::termios::tcgetpgrp;

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    let pid = getpid();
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
        // Each child is forked while still single-threaded (before any child completes setpgid).
        // SAFETY: single-threaded at this point; no mutexes held across fork.
        match unsafe { fork() }.expect("fork") {
            ForkResult::Parent { .. } => {}
            ForkResult::Child => {
                if arg == "d" {
                    // Move this child out of the foreground process group so SIGHUP does not reach it.
                    // setpgid(0,0): pid=0 means self; pgid=0 means use self's pid as new group id.
                    setpgid(Pid::from_raw(0), Pid::from_raw(0)).expect("setpgid");
                }

                let sa = SigAction::new(
                    SigHandler::Handler(handler),
                    SaFlags::empty(),
                    SigSet::empty(),
                );
                // SAFETY: handler is a valid C-callable function.
                unsafe { sigaction(Signal::SIGHUP, &sa) }.expect("sigaction SIGHUP");
                // `break` exits the fork loop in the child so it doesn't fork its own children.
                break;
            }
        }
    }

    // All processes (parent and children) reach here.
    // Arms a 60-second countdown so processes exit even if the terminal stays open.
    alarm::set(60);

    let sid = getsid(None).expect("getsid");
    println!("PID={} PGID={} SID={}", getpid(), getpgrp(), sid);

    loop {
        // pause(2) suspends until any signal arrives; always returns with EINTR.
        pause();
    }
}
