//! TLPI §26.3.3 — `prctl(PR_SET_PDEATHSIG)`: signal on parent death.
//!
//! Linux-specific: a child process can ask to receive an arbitrary signal when
//! the thread that created it terminates, via `prctl(PR_SET_PDEATHSIG, signum)`.
//! The setting is per-thread and is cleared on `execve(2)`.
//!
//! Typical use: "watchdog" children or daemons that must die when their launcher
//! exits rather than continuing as orphans under init.
//!
//! Key syscalls: `fork(2)`, `prctl(2)` with `PR_SET_PDEATHSIG`, `pause(2)`.
//!
//! Usage: `pdeath_signal`
use nix::sys::prctl;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{ForkResult, fork, getpid, getppid};

// Signal handler using write(2) directly to remain async-signal-safe.
extern "C" fn on_pdeathsig(_: libc::c_int) {
    let msg = b"[child] received parent-death signal (SIGUSR1)\n";
    // SAFETY: write(2) is async-signal-safe.
    unsafe {
        libc::write(libc::STDOUT_FILENO, msg.as_ptr().cast(), msg.len());
    }
}

fn main() {
    // SAFETY: single-threaded; no mutexes held across fork.
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // Install SIGUSR1 handler before requesting parent-death notification.
            let sa = SigAction::new(
                SigHandler::Handler(on_pdeathsig),
                SaFlags::empty(),
                SigSet::empty(),
            );
            // SAFETY: installing a well-formed C-ABI signal handler.
            match unsafe { sigaction(Signal::SIGUSR1, &sa) } {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("sigaction: {e}");
                    unsafe { libc::_exit(1) };
                }
            }

            println!("[child] PID={} PPID={}", getpid(), getppid());

            // Ask kernel to send SIGUSR1 to this child when its parent exits.
            match prctl::set_pdeathsig(Signal::SIGUSR1) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("prctl PR_SET_PDEATHSIG: {e}");
                    unsafe { libc::_exit(1) };
                }
            }
            println!("[child] PR_SET_PDEATHSIG set; waiting for parent to exit");

            // pause(2) blocks until any signal arrives; SIGUSR1 will interrupt it.
            // SAFETY: pause(2) is always safe.
            unsafe { libc::pause() };

            println!("[child] exiting after parent-death signal");
            // SAFETY: _exit avoids flushing parent's stdio buffers.
            unsafe { libc::_exit(0) };
        }
        Ok(ForkResult::Parent { child }) => {
            println!("[parent] PID={} child_PID={child}", getpid());
            println!("[parent] sleeping 200 ms then exiting (triggers child pdeathsig)");
            std::thread::sleep(std::time::Duration::from_millis(200));
            println!("[parent] exiting");
            // Return from main() — process exits, delivering PR_SET_PDEATHSIG to child.
            // init (or a subreaper) will eventually reap the orphaned child.
        }
        Err(e) => {
            eprintln!("fork: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use nix::sys::prctl;
    use nix::sys::signal::Signal;

    #[test]
    fn test_get_pdeathsig_none_by_default() {
        // A freshly-started process has no parent-death signal set.
        let sig = prctl::get_pdeathsig().expect("get_pdeathsig");
        assert_eq!(sig, None, "pdeathsig should be unset by default");
    }

    #[test]
    fn test_set_and_get_pdeathsig_roundtrip() {
        prctl::set_pdeathsig(Signal::SIGUSR1).expect("set_pdeathsig");
        let sig = prctl::get_pdeathsig().expect("get_pdeathsig");
        assert_eq!(sig, Some(Signal::SIGUSR1));
        // Reset to none (signal 0) via libc; nix has no zero-signal variant.
        // SAFETY: PR_SET_PDEATHSIG with 0 clears the setting; always safe.
        unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, 0i32, 0i32, 0i32, 0i32) };
    }
}
