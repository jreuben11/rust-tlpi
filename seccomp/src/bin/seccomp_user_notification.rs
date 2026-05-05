//! TLPI §63.6 — Seccomp user-space notification (`SECCOMP_RET_USER_NOTIF`) `[A]`.
//!
//! `SECCOMP_RET_USER_NOTIF` (Linux 5.0+) allows a supervisor process to intercept
//! and answer syscalls from a supervised process.  The kernel suspends the supervised
//! thread and delivers a notification on a file descriptor obtained via
//! `seccomp_notify_fd(3)` (after loading a filter with `SCMP_ACT_NOTIFY`).
//!
//! Workflow:
//!   1. Child installs a filter with `ScmpAction::Notify` for `mkdir(2)`, then
//!      calls `filter.get_notify_fd()` to obtain the listener fd.
//!   2. Child passes the listener fd to the parent via a pipe.
//!   3. Parent (supervisor) calls `ScmpNotifReq::receive(fd)` to block until a
//!      notification arrives, then responds with `ScmpNotifResp::new_continue()`
//!      to allow the syscall to proceed normally.
//!
//! Requires libseccomp >= 2.5.0 (API level 6) and Linux >= 5.0.
//!
//! Usage: `seccomp_user_notification`
use std::os::fd::AsRawFd;

use anyhow::{Context, Result};
use libseccomp::{
    ScmpAction, ScmpFilterContext, ScmpNotifReq, ScmpNotifResp, ScmpNotifRespFlags, ScmpSyscall,
};

fn run() -> Result<()> {
    // Create a pipe to pass the notify fd from child → parent.
    let (pipe_read, pipe_write) = nix::unistd::pipe().context("pipe")?;

    // SAFETY: fork in single-threaded context before any filter is installed.
    match unsafe { nix::unistd::fork() }.context("fork")? {
        nix::unistd::ForkResult::Parent { child } => {
            drop(pipe_write);

            // Receive the notify fd (sent as a 4-byte little-endian i32).
            let mut fd_buf = [0u8; 4];
            nix::unistd::read(pipe_read.as_raw_fd(), &mut fd_buf).context("read notify fd")?;
            drop(pipe_read);
            let notify_fd: libseccomp::ScmpFd = i32::from_le_bytes(fd_buf);
            println!("[supervisor] received notify fd = {notify_fd}");

            // Wait for one notification from the child's mkdir(2) call.
            let req = ScmpNotifReq::receive(notify_fd).context("receive notification")?;
            println!(
                "[supervisor] intercepted syscall {} from PID {}",
                req.data.syscall, req.pid
            );

            // Allow the syscall to continue normally.
            let resp = ScmpNotifResp::new_continue(req.id, ScmpNotifRespFlags::empty());
            resp.respond(notify_fd).context("respond")?;
            println!("[supervisor] sent CONTINUE response");

            nix::sys::wait::waitpid(child, None).context("waitpid")?;
            println!("[supervisor] child exited");
        }

        nix::unistd::ForkResult::Child => {
            drop(pipe_read);

            let mut filter =
                ScmpFilterContext::new_filter(ScmpAction::Allow).context("create filter")?;
            let mkdir = ScmpSyscall::from_name("mkdir").context("mkdir syscall")?;
            filter
                .add_rule(ScmpAction::Notify, mkdir)
                .context("add notify rule")?;
            filter.load().context("load filter")?;

            // get_notify_fd() requires libseccomp >= 2.5.0 (cfg flag libseccomp_v2_5).
            let notify_fd = filter.get_notify_fd().context("get_notify_fd")?;
            let fd_bytes = notify_fd.to_le_bytes();
            nix::unistd::write(&pipe_write, &fd_bytes).context("write notify fd")?;
            drop(pipe_write);

            println!("[child] filter loaded; calling mkdir(\"/tmp/seccomp_notif_test\")");
            let _ = std::fs::create_dir("/tmp/seccomp_notif_test");
            println!("[child] mkdir returned");
            std::process::exit(0);
        }
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

    #[test]
    fn test_notify_action_rule() {
        let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
        let mkdir = ScmpSyscall::from_name("mkdir").unwrap();
        let r = filter.add_rule(ScmpAction::Notify, mkdir);
        assert!(r.is_ok(), "Notify rule: {r:?}");
    }
}
