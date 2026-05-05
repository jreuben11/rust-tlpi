//! TLPI §44.7 — Run a command inside an existing namespace via `setns(2)` `[A]`.
//!
//! `setns(2)` (Linux 3.0+) allows a process to join an existing namespace by
//! opening the corresponding `/proc/<pid>/ns/<type>` symlink and passing the
//! file descriptor to `setns`.  This is how `nsenter(1)` works.
//!
//! This binary takes a PID and a namespace type, opens the appropriate
//! `/proc/<pid>/ns/<type>` file, calls `setns(2)`, then execs the given
//! command inside the target namespace.
//!
//! Usage: `ns_run <pid> <ns-type> <cmd> [args...]`
//!   ns-type: uts | ipc | net | pid | mnt | user
use std::ffi::CString;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};

fn nstype_to_flag(ns: &str) -> Option<i32> {
    match ns {
        "uts" => Some(libc::CLONE_NEWUTS),
        "ipc" => Some(libc::CLONE_NEWIPC),
        "net" => Some(libc::CLONE_NEWNET),
        "pid" => Some(libc::CLONE_NEWPID),
        "mnt" => Some(libc::CLONE_NEWNS),
        "user" => Some(libc::CLONE_NEWUSER),
        _ => None,
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        bail!("Usage: {} <pid> <ns-type> <cmd> [args...]", args[0]);
    }
    let target_pid: u32 = args[1].parse().context("invalid PID")?;
    let ns_type = &args[2];
    let nstype_flag =
        nstype_to_flag(ns_type).with_context(|| format!("unknown namespace type: {ns_type}"))?;

    let ns_path = format!("/proc/{target_pid}/ns/{ns_type}");
    let ns_file = std::fs::File::open(&ns_path).with_context(|| format!("open {ns_path}"))?;

    // setns(2): join the namespace.
    // SAFETY: ns_file is a valid open fd for a namespace file; nstype_flag is correct.
    let ret = unsafe { libc::setns(ns_file.as_raw_fd(), nstype_flag) };
    anyhow::ensure!(
        ret == 0,
        "setns({}): {}",
        ns_path,
        std::io::Error::last_os_error()
    );

    println!(
        "Joined {ns_type} namespace of PID {target_pid}; execing {:?}",
        &args[3..]
    );

    let cmd = CString::new(args[3].as_str()).context("CString cmd")?;
    let cmd_args: Vec<CString> = args[3..]
        .iter()
        .map(|s| CString::new(s.as_str()).unwrap())
        .collect();
    let argv_refs: Vec<&CString> = cmd_args.iter().collect();
    let _ = nix::unistd::execvp(&cmd, &argv_refs);
    unreachable!("execvp returned");
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::nstype_to_flag;

    #[test]
    fn test_nstype_to_flag_known() {
        assert!(nstype_to_flag("uts").is_some());
        assert!(nstype_to_flag("user").is_some());
        assert!(nstype_to_flag("net").is_some());
    }

    #[test]
    fn test_nstype_to_flag_unknown() {
        assert!(nstype_to_flag("bogus").is_none());
    }

    #[test]
    fn test_proc_self_ns_uts_exists() {
        // /proc/self/ns/uts should always exist on Linux 3.0+.
        assert!(std::path::Path::new("/proc/self/ns/uts").exists());
    }
}
