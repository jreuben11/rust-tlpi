//! TLPI §11.3 — Read `/proc/<pid>/exe` symlink to find a process's executable.
//!
//! Each process directory under `/proc/<pid>/` contains a `exe` symlink that
//! points to the absolute path of the executable image.  This is maintained
//! by the kernel in the process's `mm_struct`; it is valid even if the file
//! has been deleted (the kernel keeps a reference until the process exits,
//! but the symlink will show "(deleted)" appended in that case).
//!
//! This is useful for: process monitoring tools, privilege-escalation audits
//! (is this PID running the expected binary?), and self-discovery.
//!
//! Key: `/proc` symlinks are special — `readlink(2)` on them returns kernel
//! data, not filesystem data.
use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let pid: u32 = if args.len() == 2 {
        args[1].parse().context("pid must be a positive integer")?
    } else {
        // No argument: show our own executable path.
        std::process::id()
    };

    let link = format!("/proc/{pid}/exe");
    // readlink(2) on the /proc symlink returns the kernel-maintained exe path.
    let target = std::fs::read_link(&link).with_context(|| format!("readlink {link}"))?;
    println!("PID {pid}: exe -> {}", target.display());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_self_exe_is_absolute() {
        let link = format!("/proc/{}/exe", std::process::id());
        let target = std::fs::read_link(&link).unwrap();
        assert!(
            target.is_absolute(),
            "exe link should be absolute: {target:?}"
        );
    }
}
