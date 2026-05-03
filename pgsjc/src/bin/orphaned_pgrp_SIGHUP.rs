//! TLPI §34.7 — orphaned process group: SIGHUP + SIGCONT on orphaning.
//!
//! Usage: `orphaned_pgrp_SIGHUP {s|p} ...`
//!
//! Creates one child per argument. `s` children stop via SIGSTOP; `p` children
//! wait in `pause()`. After the parent exits (sleeping 3 s), the process group
//! becomes orphaned, and stopped members receive SIGHUP then SIGCONT.
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, fork, getpgrp, getpid, getppid, getsid};

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    // SAFETY: getpid is async-signal-safe.
    let pid = unsafe { libc::getpid() };
    eprintln!("PID={pid}: caught signal {sig}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        eprintln!("Usage: {} {{s|p}} ...", args[0]);
        std::process::exit(1);
    }

    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGHUP, &sa) }.expect("sigaction SIGHUP");
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGCONT, &sa) }.expect("sigaction SIGCONT");

    let sid = getsid(None).expect("getsid");
    println!(
        "parent: PID={}, PPID={}, PGID={}, SID={}",
        getpid(),
        getppid(),
        getpgrp(),
        sid
    );

    for arg in args.iter().skip(1) {
        // SAFETY: single-threaded at this point; no mutexes held across fork.
        match unsafe { fork() }.expect("fork") {
            ForkResult::Parent { .. } => {}

            ForkResult::Child => {
                let sid = getsid(None).expect("getsid");
                println!(
                    "child:  PID={}, PPID={}, PGID={}, SID={}",
                    getpid(),
                    getppid(),
                    getpgrp(),
                    sid
                );

                if arg == "s" {
                    println!("PID={} stopping", getpid());
                    nix::sys::signal::raise(Signal::SIGSTOP).ok();
                } else {
                    // SAFETY: alarm(2) is safe to call; no Rust-safe wrapper available.
                    unsafe { libc::alarm(60) };
                    println!("PID={} pausing", getpid());
                    // SAFETY: libc::pause() has no nix/rustix wrapper.
                    unsafe { libc::pause() };
                }

                // SAFETY: _exit avoids running atexit handlers in children.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
        }
    }

    std::thread::sleep(std::time::Duration::from_secs(3));
    println!("parent exiting");
    // Parent exits normally, orphaning the children and their process group.
}
