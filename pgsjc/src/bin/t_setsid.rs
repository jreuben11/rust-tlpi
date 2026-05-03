//! TLPI §34.2 — `setsid(2)`: create a new session.
//!
//! Forks a child that calls setsid, prints its PID/PGID/SID, then
//! verifies that opening `/dev/tty` fails (no controlling terminal).
use nix::unistd::{ForkResult, fork, getpgrp, getpid, getsid, setsid};
use rustix::fs::{Mode, OFlags, open};

fn main() {
    // SAFETY: single-threaded at this point; no mutexes held across fork.
    match unsafe { fork() }.expect("fork") {
        ForkResult::Parent { .. } => {
            // SAFETY: _exit avoids running atexit handlers in the parent.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        ForkResult::Child => {}
    }

    setsid().expect("setsid");

    let sid = getsid(None).expect("getsid");
    println!("PID={}, PGID={}, SID={}", getpid(), getpgrp(), sid);

    // Should fail — new session has no controlling terminal.
    match open("/dev/tty", OFlags::RDWR, Mode::empty()) {
        Ok(_) => eprintln!("open /dev/tty: unexpectedly succeeded"),
        Err(e) => eprintln!("open /dev/tty: failed as expected ({e})"),
    }
}
