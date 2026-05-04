//! TLPI §27.6 — Demonstrate `system(3)`: execute a shell command.
//!
//! `system(3)` forks a child, execs `/bin/sh -c <command>`, waits for the child
//! to finish, and returns the wait status. It is convenient but has two pitfalls:
//!
//! 1. **Efficiency**: spawns a shell process for every call.
//! 2. **Signal masking**: `SIGINT` and `SIGQUIT` must be ignored in the parent
//!    while the child runs (so Ctrl-C kills only the child command), and
//!    `SIGCHLD` must be blocked to prevent the `wait()` in `system()` from
//!    interfering with the caller's own SIGCHLD handler (see `system.rs`).
//!
//! This binary accepts commands as CLI arguments; each is executed in order and
//! its wait status printed, mirroring the TLPI interactive demo.
//!
//! Key functions: `system(3)`.
//!
//! Usage: `t_system <shell-command>...`
use anyhow::Result;
use nix::sys::wait::WaitStatus;

fn run_system(cmd: &str) -> Result<WaitStatus> {
    let out = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(cmd)
        .status()
        .map_err(|e| anyhow::anyhow!("sh: {e}"))?;

    // Translate std::process::ExitStatus to nix WaitStatus for uniform display.
    out.code().map_or_else(
        || {
            // Terminated by signal (Unix only).
            use std::os::unix::process::ExitStatusExt;
            let sig = out.signal().unwrap_or(0);
            let signal = nix::sys::signal::Signal::try_from(sig)
                .unwrap_or(nix::sys::signal::Signal::SIGTERM);
            Ok(WaitStatus::Signaled(
                nix::unistd::Pid::from_raw(0),
                signal,
                false,
            ))
        },
        |code| Ok(WaitStatus::Exited(nix::unistd::Pid::from_raw(0), code)),
    )
}

fn print_status(status: &WaitStatus) {
    match status {
        WaitStatus::Exited(_, code) => println!("child exited, status={code}"),
        WaitStatus::Signaled(_, sig, core) => {
            println!(
                "child killed by signal {sig:?}{}",
                if *core { " (core dumped)" } else { "" }
            );
        }
        _ => println!("other status: {status:?}"),
    }
}

fn main() -> Result<()> {
    let cmds: Vec<String> = std::env::args().skip(1).collect();
    if cmds.is_empty() {
        anyhow::bail!(
            "Usage: {} <command>...",
            std::env::args().next().unwrap_or_default()
        );
    }

    for cmd in &cmds {
        println!("Command: {cmd}");
        let status = run_system(cmd)?;
        print_status(&status);
    }
    Ok(())
}
