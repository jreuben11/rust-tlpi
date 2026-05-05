use std::process::Command;

use tempfile::tempdir;

// ── t_statfs ──────────────────────────────────────────────────────────────────

#[test]
fn test_t_statfs_root() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_statfs"))
        .arg("/")
        .output()
        .expect("t_statfs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Filesystem type"), "stdout: {s}");
    assert!(s.contains("Block size"), "stdout: {s}");
}

// ── t_statvfs ─────────────────────────────────────────────────────────────────

#[test]
fn test_t_statvfs_root() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_statvfs"))
        .arg("/")
        .output()
        .expect("t_statvfs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Block size"), "stdout: {s}");
    assert!(s.contains("Total blocks"), "stdout: {s}");
}

// ── t_mount / t_umount ────────────────────────────────────────────────────────

#[test]
#[ignore = "requires CAP_SYS_ADMIN; run with TLPI_ALLOW_DESTRUCTIVE=1 in a privileged container"]
fn test_t_mount_bind_and_umount() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run with CAP_SYS_ADMIN"
    );

    let src = tempdir().unwrap();
    std::fs::write(src.path().join("marker.txt"), b"hello").unwrap();
    let tgt = tempdir().unwrap();

    // Bind-mount src onto tgt.
    let out = Command::new(env!("CARGO_BIN_EXE_t_mount"))
        .args([
            src.path().to_str().unwrap(),
            tgt.path().to_str().unwrap(),
            "none",
            "bind",
        ])
        .output()
        .expect("t_mount");
    assert!(
        out.status.success(),
        "mount: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Mount succeeded"), "stdout: {s}");

    // The marker should be visible at the target.
    assert!(
        tgt.path().join("marker.txt").exists(),
        "bind mount should expose src files at target"
    );

    // Lazy-unmount the target.
    let out = Command::new(env!("CARGO_BIN_EXE_t_umount"))
        .args([tgt.path().to_str().unwrap(), "--detach"])
        .output()
        .expect("t_umount");
    assert!(
        out.status.success(),
        "umount: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Unmount succeeded"), "stdout: {s}");
}
