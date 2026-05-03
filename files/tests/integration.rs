use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

use tempfile::tempdir;

// ── t_stat ────────────────────────────────────────────────────────────────────

#[test]
fn test_t_stat_on_regular_file() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("test.txt");
    std::fs::write(&f, b"data").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_stat"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("regular file"));
    assert!(s.contains("Size:"));
}

// ── file_perms ────────────────────────────────────────────────────────────────

#[test]
fn test_file_perms_chmod() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("perm.txt");
    std::fs::write(&f, b"x").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_file_perms"))
        .args([f.to_str().unwrap(), "600"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

// ── t_umask ───────────────────────────────────────────────────────────────────

#[test]
fn test_t_umask_masks_permissions() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("masked.txt");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_umask"))
        .args([f.to_str().unwrap(), "022"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // 0666 & ~022 = 0644
    assert_eq!(
        std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
        0o644
    );
}

// ── t_utime ───────────────────────────────────────────────────────────────────

#[test]
fn test_t_utime_sets_timestamps() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("ts.txt");
    std::fs::write(&f, b"x").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_utime"))
        .args([f.to_str().unwrap(), "1000000000", "1000000001"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::metadata(&f).unwrap().mtime(), 1_000_000_001);
}

// ── t_utimes ──────────────────────────────────────────────────────────────────

#[test]
fn test_t_utimes_nanosecond_precision() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("ns.txt");
    std::fs::write(&f, b"x").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_utimes"))
        .args([
            f.to_str().unwrap(),
            "1000000000",
            "123456789",
            "1000000001",
            "987654321",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::metadata(&f).unwrap().mtime(), 1_000_000_001);
}
