//! TLPI §34.2 — `setsid(2)`: create a new session and lose the controlling terminal.
//!
//! `setsid(2)` makes the calling process a session leader of a new session AND a new
//! process group, with no controlling terminal. The call fails with EPERM if the caller
//! is already a process group leader — hence the fork: the child is NOT a group leader
//! (its PGID is the parent's PID, not its own PID), so `setsid` succeeds.
//! After `setsid`, `PID == PGID == SID`, and opening `/dev/tty` returns `ENXIO`
//! because the new session has no controlling terminal yet.
//! This is the first step in the standard Unix daemon creation recipe.
//!
//! Usage: `t_setsid`
use nix::unistd::{ForkResult, fork, getpgrp, getpid, getsid, setsid};
use rustix::fs::{Mode, OFlags, open};

fn main() {
    // Fork so the child is not a process group leader (its PGID == parent's PID ≠ child's PID).
    // setsid(2) requires the caller to not be a process group leader.
    // SAFETY: single-threaded at this point; no mutexes held across fork.
    match unsafe { fork() }.expect("fork") {
        ForkResult::Parent { .. } => {
            // Parent exits immediately; we only care about the child's new session.
            // _exit avoids double-flushing stdio buffers inherited from the shell.
            // SAFETY: _exit avoids running atexit handlers in the parent.
            unsafe { libc::_exit(libc::EXIT_SUCCESS) };
        }
        ForkResult::Child => {}
    }

    // After setsid: PID == PGID == SID; the process is the sole member of a new session.
    setsid().expect("setsid");

    let sid = getsid(None).expect("getsid");
    println!("PID={}, PGID={}, SID={}", getpid(), getpgrp(), sid);

    // A new session has no controlling terminal; opening /dev/tty fails with ENXIO.
    // The controlling terminal is only acquired later by opening a terminal device
    // (or explicitly via TIOCSCTTY ioctl) while no other session controls it.
    match open("/dev/tty", OFlags::RDWR, Mode::empty()) {
        Ok(_) => eprintln!("open /dev/tty: unexpectedly succeeded"),
        Err(e) => eprintln!("open /dev/tty: failed as expected ({e})"),
    }
}
