use std::process::Command;

// ── t_ftok ────────────────────────────────────────────────────────────────────

#[test]
fn test_t_ftok_prints_key_for_existing_file() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_ftok"))
        .args(["/etc/passwd", "1"])
        .output()
        .expect("t_ftok failed");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("key="), "stdout: {s}");
}

#[test]
fn test_t_ftok_nonexistent_file_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_ftok"))
        .args(["/nonexistent-zzz/file", "1"])
        .output()
        .expect("t_ftok failed to spawn");
    assert!(!out.status.success(), "expected failure for missing file");
}

// ── svmsg_demo_server ─────────────────────────────────────────────────────────

#[test]
#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_svmsg_demo_server_creates_queue() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1"
    );

    let out = Command::new(env!("CARGO_BIN_EXE_svmsg_demo_server"))
        .arg("/etc/passwd")
        .output()
        .expect("svmsg_demo_server failed");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Queue created"), "stdout: {s}");
}
