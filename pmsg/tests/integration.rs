use std::process::Command;

fn mq_name() -> String {
    format!("/tlpi-test-{}-pmsg", std::process::id())
}

fn pmsg_unlink(name: &str) {
    let _ = Command::new(env!("CARGO_BIN_EXE_pmsg_unlink"))
        .arg(name)
        .output();
}

// ── pmsg lifecycle ────────────────────────────────────────────────────────────

#[test]
fn test_pmsg_create_getattr_send_receive_unlink() {
    let name = mq_name();
    // Ensure no stale queue from a previous run.
    pmsg_unlink(&name);

    // Create the queue.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_create"))
        .args(["-c", &name])
        .output()
        .expect("pmsg_create failed");
    assert!(
        out.status.success(),
        "pmsg_create: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Inspect attributes.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_getattr"))
        .arg(&name)
        .output()
        .expect("pmsg_getattr failed");
    assert!(
        out.status.success(),
        "pmsg_getattr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Maximum messages"), "getattr stdout: {s}");

    // Send a message.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_send"))
        .args([&name, "hello"])
        .output()
        .expect("pmsg_send failed");
    assert!(
        out.status.success(),
        "pmsg_send: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Receive the message.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_receive"))
        .arg(&name)
        .output()
        .expect("pmsg_receive failed");
    assert!(
        out.status.success(),
        "pmsg_receive: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("hello"), "receive stdout: {s}");

    // Clean up.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_unlink"))
        .arg(&name)
        .output()
        .expect("pmsg_unlink failed");
    assert!(
        out.status.success(),
        "pmsg_unlink: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn test_pmsg_create_exclusive_fails_on_duplicate() {
    let name = mq_name() + "-excl";
    pmsg_unlink(&name);

    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_create"))
        .args(["-c", "-x", &name])
        .output()
        .expect("pmsg_create");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    // Second creation with -x should fail (EEXIST).
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_create"))
        .args(["-c", "-x", &name])
        .output()
        .expect("pmsg_create");
    assert!(!out.status.success(), "expected EEXIST on duplicate create");

    pmsg_unlink(&name);
}
