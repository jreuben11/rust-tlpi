//! TLPI §34.5 — monitor job-control signal delivery in a pipeline.
//!
//! All processes in a pipeline share the same process group (the shell puts them there
//! before exec). When the user presses Ctrl-C or Ctrl-Z, the terminal driver sends
//! `SIGINT`/`SIGTSTP` to every process in that foreground process group simultaneously.
//! This program chains a sequence number through the pipeline via binary `i32` on stdin/stdout
//! to show which pipeline stage (`cmd_num`) received the signal. `SIGCONT` is also caught to
//! show when the shell resumes the whole job with `fg` or `bg`.
//!
//! Usage: `job_mon | job_mon | job_mon`  (run as a 3-stage pipeline)
use std::io::{Read as _, Write as _};
use std::sync::atomic::{AtomicI32, Ordering};

use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};
use nix::unistd::{getpgrp, getpid, getppid, getsid, pause};
use rustix::stdio::{stderr, stdin, stdout};
use rustix::termios::tcgetpgrp;

static CMD_NUM: AtomicI32 = AtomicI32::new(0);

extern "C" fn handler(sig: libc::c_int) {
    // Non-async-signal-safe output; same caveat as C version (§21.1.2). Demo only.
    let pid = getpid();
    let pgrp = getpgrp();
    let cmd_num = CMD_NUM.load(Ordering::Relaxed);

    if pid == pgrp
        && let Ok(fg) = tcgetpgrp(stderr())
    {
        eprintln!("Terminal FG process group: {}", fg.as_raw_nonzero());
    }
    eprintln!("Process {pid} ({cmd_num}) received signal {sig}");

    if sig == Signal::SIGTSTP as libc::c_int {
        // Re-raise SIGSTOP (not SIGTSTP) so the process actually stops; SIGTSTP
        // can be caught but SIGSTOP cannot, guaranteeing the suspension.
        raise(Signal::SIGSTOP).ok();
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
        // First stage of the pipeline: stdin is the terminal.
        // Print the header and seed the command counter at 0.
        if let Ok(fg) = tcgetpgrp(stdin()) {
            eprintln!("Terminal FG process group: {}", fg.as_raw_nonzero());
        }
        eprintln!("Command   PID  PPID  PGRP   SID");
        CMD_NUM.store(0, Ordering::Relaxed);
    } else {
        // Intermediate/last stage: read the predecessor's counter from the pipe.
        // The 4-byte native-endian encoding is a simple binary protocol to avoid
        // the complexity of line-buffered text parsing across forked pipe stages.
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
        // Pass the incremented counter to the next pipeline stage.
        std::io::stdout()
            .write_all(&cmd_num.to_ne_bytes())
            .expect("write cmdNum to pipe");
    }

    loop {
        // pause(2) suspends until any signal arrives; always returns with EINTR.
        pause();
    }
}
