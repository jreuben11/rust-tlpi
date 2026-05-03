use tempfile::tempdir;

// ── copy ─────────────────────────────────────────────────────────────────────

#[test]
fn test_copy_roundtrip() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src.txt");
    let dst = dir.path().join("dst.txt");
    std::fs::write(&src, b"hello rust\n").unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_copy"))
        .args([src.to_str().unwrap(), dst.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read(&dst).unwrap(), b"hello rust\n");
}

// ── seek_io ───────────────────────────────────────────────────────────────────

#[test]
fn test_seek_io_write_read() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("sparse");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_seek_io"))
        .args([f.to_str().unwrap(), "whello", "s10", "wworld", "s0", "r15"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Wrote 5 bytes"));
    assert!(s.contains("Read 15 bytes"));
}

// ── atomic_append ─────────────────────────────────────────────────────────────

#[test]
fn test_atomic_append_writes_correct_bytes() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("appended");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_atomic_append"))
        .args([f.to_str().unwrap(), "100"])
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = std::fs::read(&f).unwrap();
    assert_eq!(bytes.len(), 100);
    assert!(bytes.iter().all(|&b| b == b'x'));
}

// ── bad_exclusive_open ────────────────────────────────────────────────────────

#[test]
fn test_exclusive_open_good_succeeds_once_fails_twice() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("excl");
    let bin = env!("CARGO_BIN_EXE_bad_exclusive_open");
    let first = std::process::Command::new(bin)
        .args(["good", f.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(first.success());
    let second = std::process::Command::new(bin)
        .args(["good", f.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(!second.success(), "second O_EXCL open should fail");
}

// ── multi_descriptors ─────────────────────────────────────────────────────────

#[test]
fn test_multi_descriptors_shared_offset() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("mfd");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_multi_descriptors"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("fd1 and fd3 share the same offset: true"));
}

// ── t_readv ───────────────────────────────────────────────────────────────────

#[test]
fn test_readv_writev_scatter_gather() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("vec");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_readv"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("writev wrote 20 bytes"));
    assert!(s.contains("readv read 20 bytes"));
}

// ── t_truncate ────────────────────────────────────────────────────────────────

#[test]
fn test_truncate_extends_and_shrinks() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("trunc");
    std::fs::write(&f, b"hello world").unwrap();
    let bin = env!("CARGO_BIN_EXE_t_truncate");
    // Extend to 20 bytes.
    assert!(
        std::process::Command::new(bin)
            .args([f.to_str().unwrap(), "20"])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(std::fs::metadata(&f).unwrap().len(), 20);
    // Shrink to 3 bytes.
    assert!(
        std::process::Command::new(bin)
            .args([f.to_str().unwrap(), "3"])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(std::fs::read(&f).unwrap(), b"hel");
}

// ── large_file ────────────────────────────────────────────────────────────────

#[test]
fn test_large_file_creates_sparse_file() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("large");
    let offset: u64 = 4 * 1024 * 1024 * 1024;
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_large_file"))
        .args([f.to_str().unwrap(), &offset.to_string()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::metadata(&f).unwrap().len(), offset + 1);
}

// ── close_range ───────────────────────────────────────────────────────────────

#[test]
fn test_close_range_high_fds() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_close_range"))
        .args(["100", "200"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("close_range(100, 200) succeeded"));
}
