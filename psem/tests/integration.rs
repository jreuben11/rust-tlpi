use std::process::Command;

// Unique semaphore name scoped to this test run's PID to avoid collisions ([D] guard).
fn sem_name() -> String {
    format!("/tlpi-test-{}-psem", std::process::id())
}

// ── psem lifecycle ────────────────────────────────────────────────────────────

#[test]
fn test_psem_lifecycle_create_getvalue_post_wait_unlink() {
    let name = sem_name();

    // Create semaphore with initial value 1.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_create"))
        .args(["-c", "-v", "1", &name])
        .output()
        .expect("psem_create");
    assert!(
        out.status.success(),
        "create: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // psem_getvalue should print "1".
    let out = Command::new(env!("CARGO_BIN_EXE_psem_getvalue"))
        .arg(&name)
        .output()
        .expect("psem_getvalue");
    assert!(
        out.status.success(),
        "getvalue: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1");

    // trywait: non-blocking decrement to 0.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_trywait"))
        .arg(&name)
        .output()
        .expect("psem_trywait");
    assert!(
        out.status.success(),
        "trywait: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Value should now be 0.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_getvalue"))
        .arg(&name)
        .output()
        .expect("psem_getvalue after trywait");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "0");

    // post: increment back to 1.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_post"))
        .arg(&name)
        .output()
        .expect("psem_post");
    assert!(
        out.status.success(),
        "post: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Value should be back to 1.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_getvalue"))
        .arg(&name)
        .output()
        .expect("psem_getvalue after post");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1");

    // wait: blocking decrement (semaphore is 1 so it won't block).
    let out = Command::new(env!("CARGO_BIN_EXE_psem_wait"))
        .arg(&name)
        .output()
        .expect("psem_wait");
    assert!(
        out.status.success(),
        "wait: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // timedwait with 1-second timeout on a zero semaphore should fail (ETIMEDOUT).
    let out = Command::new(env!("CARGO_BIN_EXE_psem_timedwait"))
        .args([&name, "1"])
        .output()
        .expect("psem_timedwait");
    assert!(
        !out.status.success(),
        "timedwait should fail on zero semaphore"
    );

    // Unlink the named semaphore.
    let out = Command::new(env!("CARGO_BIN_EXE_psem_unlink"))
        .arg(&name)
        .output()
        .expect("psem_unlink");
    assert!(
        out.status.success(),
        "unlink: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// ── thread_incr_psem ──────────────────────────────────────────────────────────

#[test]
fn test_thread_incr_psem_completes_with_correct_count() {
    let name = format!("/tlpi-test-{}-tipsem", std::process::id());

    // Create semaphore with initial value 1 (used as a mutex).
    let out = Command::new(env!("CARGO_BIN_EXE_psem_create"))
        .args(["-c", "-v", "1", &name])
        .output()
        .expect("psem_create for thread_incr_psem");
    assert!(out.status.success());

    // Run thread_incr_psem with 2 threads × 1000 loops.
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr_psem"))
        .args([&name, "1000"])
        .output()
        .expect("thread_incr_psem");

    // Unlink regardless of outcome.
    let _ = Command::new(env!("CARGO_BIN_EXE_psem_unlink"))
        .arg(&name)
        .output();

    assert!(
        out.status.success(),
        "thread_incr_psem: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("2000"), "expected final count 2000, got: {s}");
}
