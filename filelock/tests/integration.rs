use std::process::Stdio;

use tempfile::tempdir;

#[test]
fn test_region_locking_no_conflict() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("lock.dat");
    std::fs::write(&f, b"data").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_region_locking"))
        .args([f.to_str().unwrap(), "r", "0", "4"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("No conflicting lock"));
}

// ── i_fcntl_locking ───────────────────────────────────────────────────────────

#[test]
fn test_i_fcntl_locking_acquires_write_lock() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("fcntl.dat");
    std::fs::write(&f, b"x".repeat(16)).unwrap();

    // Closing stdin (EOF from Stdio::null) makes read_line return immediately,
    // so the binary acquires the lock, prints, and exits without waiting.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_i_fcntl_locking"))
        .args([f.to_str().unwrap(), "w", "0", "8"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("write lock"), "stdout: {s}");
}

#[test]
fn test_i_fcntl_locking_conflict_returns_error() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("fcntl_conflict.dat");
    std::fs::write(&f, b"x".repeat(16)).unwrap();

    // Process 1 holds a write lock (stdin piped → blocks on read_line).
    let mut holder = std::process::Command::new(env!("CARGO_BIN_EXE_i_fcntl_locking"))
        .args([f.to_str().unwrap(), "w", "0", "8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));

    // Process 2 tries the same range without waiting (F_SETLK → EAGAIN).
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_i_fcntl_locking"))
        .args([f.to_str().unwrap(), "w", "0", "8"])
        .stdin(Stdio::null())
        .output()
        .unwrap();

    // Release holder now that we have process 2's result.
    holder.kill().ok();
    holder.wait().ok();

    assert!(
        !out.status.success(),
        "expected EAGAIN failure, got success"
    );
}

// ── t_flock ───────────────────────────────────────────────────────────────────

#[test]
fn test_t_flock_acquires_shared_lock() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("flock.dat");
    std::fs::write(&f, b"data").unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_flock"))
        .args([f.to_str().unwrap(), "s"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("shared"), "stdout: {s}");
}

#[test]
fn test_t_flock_acquires_exclusive_lock() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("flock_excl.dat");
    std::fs::write(&f, b"data").unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_flock"))
        .args([f.to_str().unwrap(), "x"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("exclusive"), "stdout: {s}");
}
