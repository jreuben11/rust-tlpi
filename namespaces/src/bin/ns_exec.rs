//! TLPI §44.7 — Join multiple namespaces by explicit `/proc` paths then exec `[A]`.
//!
//! `ns_exec` is a companion to `ns_run`: where `ns_run` takes a PID and a
//! namespace type string, `ns_exec` accepts namespace file paths directly
//! (e.g. `/proc/12345/ns/uts`), allowing the caller to join namespaces from
//! different PIDs or to specify the path exactly.
//!
//! For each path argument, the binary opens the file and calls `setns(2)` to
//! join that namespace.  After all joins succeed, the supplied command is
//! executed via `execvp(3)`.
//!
//! `[A]` — calls `setns(2)` which modifies process namespace state.
//!
//! Usage: `ns_exec <ns-file> [<ns-file>...] -- <cmd> [args...]`
//! Example: `ns_exec /proc/1234/ns/uts /proc/1234/ns/mnt -- bash`
use std::ffi::CString;
use std::os::fd::AsRawFd as _;

use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        bail!(
            "Usage: {} <ns-file> [<ns-file>...] -- <cmd> [args...]",
            args[0]
        );
    }

    // Split on "--" separator.
    let sep = args.iter().position(|a| a == "--").with_context(|| {
        format!(
            "missing '--' separator; Usage: {} <ns-file>... -- <cmd>",
            args[0]
        )
    })?;

    let ns_files = &args[1..sep];
    let cmd_args = &args[sep + 1..];
    if cmd_args.is_empty() {
        bail!("no command supplied after '--'");
    }

    // Join each namespace in order.
    for ns_path in ns_files {
        let file = std::fs::File::open(ns_path)
            .with_context(|| format!("open namespace file {ns_path}"))?;
        // setns(2) with nstype=0 lets the kernel infer the namespace type from the fd.
        // SAFETY: fd is a valid open namespace file; nstype=0 is accepted by the kernel.
        let rc = unsafe { libc::setns(file.as_raw_fd(), 0) };
        anyhow::ensure!(
            rc == 0,
            "setns({}): {}",
            ns_path,
            std::io::Error::last_os_error()
        );
        println!("Joined namespace: {ns_path}");
    }

    // Execute the command inside the joined namespace(s).
    let cmd = CString::new(cmd_args[0].as_str()).context("CString cmd")?;
    let cstr_args: Vec<CString> = cmd_args
        .iter()
        .map(|s| CString::new(s.as_str()).unwrap())
        .collect();
    let argv_refs: Vec<&CString> = cstr_args.iter().collect();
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
    #[test]
    fn test_proc_self_ns_files_exist() {
        for ns in &["uts", "ipc", "net", "pid", "mnt", "user"] {
            let path = format!("/proc/self/ns/{ns}");
            assert!(
                std::path::Path::new(&path).exists(),
                "{path} should exist on Linux 3.0+"
            );
        }
    }

    #[test]
    fn test_own_uts_ns_fd_is_valid() {
        // Verify we can open our own namespace fd (setns itself needs CAP_SYS_ADMIN).
        use std::os::fd::AsRawFd as _;
        let file = std::fs::File::open("/proc/self/ns/uts").expect("open own uts ns");
        assert!(file.as_raw_fd() >= 0);
    }
}
