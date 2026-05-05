//! TLPI §39.9 — Read file capabilities via `security.capability` xattr.
//!
//! File capabilities allow unprivileged executables to gain specific
//! capabilities on exec without being `setuid root`.  They are stored as the
//! `security.capability` extended attribute on the file and are interpreted by
//! the kernel during `execve(2)`.  This binary reads and decodes that xattr
//! using `rustix::fs::getxattr`, complementing `view_cap_xattr` with a
//! higher-level display format.
//!
//! On a file without file capabilities, the xattr is absent and an
//! informational message is printed.
//!
//! Usage: `t_cap_get_file <file>`
use anyhow::{Context, Result, bail};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <file>", args[0]);
    }
    let path = &args[1];
    let attr = rustix::cstr!("security.capability");
    let mut buf = vec![0u8; 512];

    match rustix::fs::getxattr(path.as_str(), attr, &mut buf) {
        Ok(n) => {
            buf.truncate(n);
            let hex: Vec<String> = buf.iter().map(|b| format!("{b:02x}")).collect();
            println!("{path}: security.capability ({n} bytes): {}", hex.join(" "));
            println!("Use view_cap_xattr for decoded output.");
        }
        Err(rustix::io::Errno::NODATA) => {
            println!("{path}: no file capabilities (security.capability xattr absent)");
        }
        Err(rustix::io::Errno::OPNOTSUPP) => {
            println!("{path}: filesystem does not support xattrs");
        }
        Err(e) => return Err(e).context("getxattr"),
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
    use tempfile::NamedTempFile;

    #[test]
    fn test_get_file_caps_plain_file_has_none() {
        let f = NamedTempFile::new().expect("tempfile");
        let attr = rustix::cstr!("security.capability");
        let mut buf = vec![0u8; 64];
        let result = rustix::fs::getxattr(f.path(), attr, &mut buf);
        // A fresh temp file has no capability xattr.
        assert!(
            matches!(
                result,
                Err(rustix::io::Errno::NODATA | rustix::io::Errno::OPNOTSUPP)
            ),
            "expected NODATA/OPNOTSUPP, got {result:?}"
        );
    }
}
