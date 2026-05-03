//! TLPI §34.5 — monitor job-control signals in a pipeline.
//!
//! Usage: `job_mon | job_mon | job_mon`
//!
//! Each instance reads a sequence number from its stdin (if not a tty),
//! increments it, prints process info, then writes it to stdout (if not a tty).
//! Demonstrates SIGINT, SIGTSTP, and SIGCONT delivery across a pipeline.
use std::io::{Read as _, Write as _};
use std::sync::atomic::{AtomicI32, Ordering};

use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, sigaction};
use nix::unistd::{getpgrp, getpid, getppid, getsid};
use rustix::stdio::{stderr, stdin, stdout};
use rustix::termios::tcgetpgrp;

static CMD_NUM: AtomicI32 = AtomicI32::new(0);

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    // SAFETY: getpid/getpgrp are async-signal-safe.
    let pid = unsafe { libc::getpid() };
    let pgrp = unsafe { libc::getpgrp() };
    let cmd_num = CMD_NUM.load(Ordering::Relaxed);

    if pid == pgrp
        && let Ok(fg) = tcgetpgrp(stderr())
    {
        eprintln!("Terminal FG process group: {}", fg.as_raw_nonzero());
    }
    eprintln!("Process {pid} ({cmd_num}) received signal {sig}");

    if sig == libc::SIGTSTP {
        // SAFETY: raise is async-signal-safe.
        unsafe { libc::raise(libc::SIGSTOP) };
    }
}

fn main() {
    let sa = SigAction::new(
        SigHandler::Handler(handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGINT, &sa) }.expect("sigaction SIGINT");
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGTSTP, &sa) }.expect("sigaction SIGTSTP");
    // SAFETY: handler is a valid C-callable function.
    unsafe { sigaction(Signal::SIGCONT, &sa) }.expect("sigaction SIGCONT");

    if rustix::termios::isatty(stdin()) {
        if let Ok(fg) = tcgetpgrp(stdin()) {
            eprintln!("Terminal FG process group: {}", fg.as_raw_nonzero());
        }
        eprintln!("Command   PID  PPID  PGRP   SID");
        CMD_NUM.store(0, Ordering::Relaxed);
    } else {
        let mut buf = [0u8; 4];
        std::io::stdin()
            .read_exact(&mut buf)
            .expect("read cmdNum from pipe");
        CMD_NUM.store(i32::from_ne_bytes(buf), Ordering::Relaxed);
    }

    let cmd_num = CMD_NUM.fetch_add(1, Ordering::Relaxed) + 1;
    let sid = getsid(None).expect("getsid");
    eprintln!(
        "{cmd_num:4}    {:5} {:5} {:5} {:5}",
        getpid(),
        getppid(),
        getpgrp(),
        sid
    );

    if !rustix::termios::isatty(stdout()) {
        std::io::stdout()
            .write_all(&cmd_num.to_ne_bytes())
            .expect("write cmdNum to pipe");
    }

    loop {
        // SAFETY: libc::pause() has no nix/rustix wrapper.
        unsafe { libc::pause() };
    }
}
