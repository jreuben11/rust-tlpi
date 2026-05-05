//! TLPI §45.2 — Demonstrate `ftok(3)` IPC key generation (`t_ftok`).
//!
//! `ftok(3)` derives a `key_t` from a file's inode and device numbers combined
//! with an 8-bit project identifier.  The same file + proj-id combination always
//! yields the same key on the same machine; the key changes if the file is
//! replaced (new inode) or the proj-id differs.
//!
//! Usage: `t_ftok <file> <proj-id-char>`
use std::ffi::CString;

use anyhow::{Context, Result};

fn ftok_key(path: &str, proj_id: u8) -> Result<libc::key_t> {
    let cpath = CString::new(path).context("path contains NUL")?;
    // SAFETY: cpath is a valid NUL-terminated string; proj_id is a non-zero byte.
    let key = unsafe { libc::ftok(cpath.as_ptr(), libc::c_int::from(proj_id)) };
    if key == -1 {
        return Err(anyhow::anyhow!("ftok: {}", std::io::Error::last_os_error()));
    }
    Ok(key)
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        anyhow::bail!("Usage: {} <file> <proj-id-char>", args[0]);
    }

    let path = &args[1];
    let proj_char = args[2]
        .bytes()
        .next()
        .context("proj-id must be a non-empty string")?;
    if proj_char == 0 {
        anyhow::bail!("proj-id char must be non-NUL");
    }

    // SAFETY: stat(2) on a valid path string.
    let mut sb: libc::stat = unsafe { std::mem::zeroed() };
    let cpath = CString::new(path.as_str()).context("path contains NUL")?;
    let rc = unsafe { libc::stat(cpath.as_ptr(), &raw mut sb) };
    if rc != 0 {
        return Err(anyhow::anyhow!("stat: {}", std::io::Error::last_os_error()));
    }

    let key = ftok_key(path, proj_char)?;

    println!(
        "key={key:#010x}  inode={:#x}  device={:#x}  proj={:#x}",
        sb.st_ino, sb.st_dev, proj_char
    );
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
    use super::ftok_key;

    #[test]
    fn test_ftok_key_existing_file_nonzero() {
        // ftok on an existing file with a non-zero proj-id should succeed.
        let key = ftok_key("/etc/passwd", b'A').expect("ftok /etc/passwd");
        // key_t is i32 on Linux; -1 means error (already checked in ftok_key).
        assert_ne!(key, -1);
    }

    #[test]
    fn test_ftok_key_nonexistent_file_is_error() {
        assert!(ftok_key("/nonexistent-path-xyz/file", b'A').is_err());
    }

    #[test]
    fn test_ftok_key_same_inputs_produce_same_key() {
        let k1 = ftok_key("/etc/passwd", b'Z').expect("ftok 1");
        let k2 = ftok_key("/etc/passwd", b'Z').expect("ftok 2");
        assert_eq!(k1, k2);
    }

    #[test]
    fn test_ftok_key_different_proj_id_different_key() {
        let k1 = ftok_key("/etc/passwd", b'A').expect("ftok A");
        let k2 = ftok_key("/etc/passwd", b'B').expect("ftok B");
        assert_ne!(k1, k2);
    }
}
