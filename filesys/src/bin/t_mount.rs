//! TLPI §14.8 — Legacy `mount(2)` with `MS_*` flags `[A]`.
//!
//! `mount(2)` attaches a filesystem to a location in the directory tree.
//! Common flags:
//!   `MS_RDONLY`  — mount read-only
//!   `MS_NOSUID`  — ignore setuid/setgid bits
//!   `MS_NOEXEC`  — disallow execution of programs
//!   `MS_BIND`    — bind-mount: make a tree visible at a second location
//!   `MS_REMOUNT` — change flags on an existing mount without unmounting
//!
//! Requires `CAP_SYS_ADMIN`.  Typically used inside a user or mount namespace
//! where the process has the necessary capability.
//!
//! Usage: `t_mount <source> <target> <fstype> [flags]`
//!   flags: rdonly, nosuid, noexec, bind (comma-separated)
//! Example: `t_mount /dev/sdb1 /mnt ext4 rdonly`
use anyhow::{Context, Result, bail};

fn parse_flags(flags_str: &str) -> libc::c_ulong {
    let mut flags: libc::c_ulong = 0;
    for flag in flags_str.split(',') {
        match flag.trim() {
            "rdonly" => flags |= libc::MS_RDONLY,
            "nosuid" => flags |= libc::MS_NOSUID,
            "noexec" => flags |= libc::MS_NOEXEC,
            "nodev" => flags |= libc::MS_NODEV,
            "bind" => flags |= libc::MS_BIND,
            "remount" => flags |= libc::MS_REMOUNT,
            "" => {}
            other => eprintln!("Warning: unknown flag: {other}"),
        }
    }
    flags
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        bail!("Usage: {} <source> <target> <fstype> [flags]", args[0]);
    }

    let source = std::ffi::CString::new(args[1].as_str()).context("source")?;
    let target = std::ffi::CString::new(args[2].as_str()).context("target")?;
    let fstype = std::ffi::CString::new(args[3].as_str()).context("fstype")?;
    let flags = if args.len() >= 5 {
        parse_flags(&args[4])
    } else {
        0
    };

    println!(
        "Mounting {} → {} (type={}, flags=0x{flags:x})",
        args[1], args[2], args[3]
    );

    // SAFETY: mount(2) requires CAP_SYS_ADMIN; source/target/fstype are valid C strings.
    let ret = unsafe {
        libc::mount(
            source.as_ptr(),
            target.as_ptr(),
            fstype.as_ptr(),
            flags,
            std::ptr::null(),
        )
    };
    anyhow::ensure!(
        ret == 0,
        "mount({} → {}): {}",
        args[1],
        args[2],
        std::io::Error::last_os_error()
    );

    println!("Mount succeeded");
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
    use super::parse_flags;

    #[test]
    fn test_parse_flags_empty() {
        assert_eq!(parse_flags(""), 0);
    }

    #[test]
    fn test_parse_flags_rdonly() {
        let f = parse_flags("rdonly");
        assert_eq!(f, libc::MS_RDONLY);
    }

    #[test]
    fn test_parse_flags_combined() {
        let f = parse_flags("rdonly,nosuid,noexec");
        assert_eq!(f, libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NOEXEC);
    }
}
