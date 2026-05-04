//! TLPI §34.7 — orphaned process group: `SIGHUP` + `SIGCONT` sent on orphaning.
//!
//! A process group becomes *orphaned* when no member's parent is in a different
//! process group within the same session (POSIX definition). If any member of the
//! newly orphaned group is stopped, the kernel sends `SIGHUP` then `SIGCONT` to the
//! entire group — this ensures stopped processes are not silently abandoned.
//! Here the parent exits after 3 s, orphaning its children in the same group.
//! Children started with `s` call `raise(SIGSTOP)` to stop themselves; they will
//! receive `SIGHUP + SIGCONT` upon orphaning. Children with `p` use `pause()` and
//! will receive only `SIGHUP` (they were not stopped, so `SIGCONT` is not sent).
//!
//! Usage: `orphaned_pgrp_SIGHUP {s|p} ...`
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, alarm, fork, getpgrp, getpid, getppid, getsid, pause};

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    let pid = getpid();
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
                    // Fallback timeout so the child exits even if SIGHUP never arrives.
                    alarm::set(60);
                    println!("PID={} pausing", getpid());
                    // pause(2) suspends until any signal is delivered.
                    pause();
                }

                // SAFETY: _exit avoids running atexit handlers in children.
                unsafe { libc::_exit(libc::EXIT_SUCCESS) };
            }
        }
    }

    // 3-second delay gives the children time to reach their stopped/paused state
    // before the parent exits and orphans the group.
    std::thread::sleep(std::time::Duration::from_secs(3));
    println!("parent exiting");
    // When the parent returns from main, all children share its process group but their
    // parent (this process) is now gone — the group is orphaned. The kernel checks for
    // stopped members and delivers SIGHUP + SIGCONT to the whole group.
}
