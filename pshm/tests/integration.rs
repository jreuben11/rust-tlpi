use std::process::Command;

// Unique shared-memory object name scoped to this test run's PID ([D] guard).
fn shm_name() -> String {
    format!("/tlpi-test-{}-pshm", std::process::id())
}

// ── pshm lifecycle ────────────────────────────────────────────────────────────

#[test]
fn test_pshm_lifecycle_create_write_read_unlink() {
    let name = shm_name();
    let payload = "hello-pshm-roundtrip";

    // Create a 64-byte shared memory object.
    let out = Command::new(env!("CARGO_BIN_EXE_pshm_create"))
        .args(["-c", &name, "64"])
        .output()
        .expect("pshm_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Write the payload string into the object (also resizes to payload length).
    let out = Command::new(env!("CARGO_BIN_EXE_pshm_write"))
        .args([&name, payload])
        .output()
        .expect("pshm_write");
    assert!(
        out.status.success(),
        "write: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Read back and verify the payload appears on stdout.
    let out = Command::new(env!("CARGO_BIN_EXE_pshm_read"))
        .arg(&name)
        .output()
        .expect("pshm_read");
    assert!(
        out.status.success(),
        "read: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains(payload), "pshm_read stdout: {s}");

    // Unlink the named shared memory object.
    let out = Command::new(env!("CARGO_BIN_EXE_pshm_unlink"))
        .arg(&name)
        .output()
        .expect("pshm_unlink");
    assert!(
        out.status.success(),
        "unlink: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
