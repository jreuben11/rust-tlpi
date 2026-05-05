use std::process::{Command, Stdio};
use std::time::Duration;

fn mq_name() -> String {
    format!("/tlpi-test-{}-pmsg", std::process::id())
}

fn pmsg_unlink(name: &str) {
    let _ = Command::new(env!("CARGO_BIN_EXE_pmsg_unlink"))
        .arg(name)
        .output();
}

fn mq_test_name(suffix: &str) -> String {
    format!("/tlpi-notify-{}-{suffix}", std::process::id())
}

fn pmsg_cleanup(name: &str) {
    let _ = Command::new(env!("CARGO_BIN_EXE_pmsg_unlink"))
        .arg(name)
        .output();
}

/// Shared helper: spawn a notify binary, send one message, collect output.
/// Returns the captured stdout as a String.
fn run_notify_test(bin_exe: &str, suffix: &str) -> String {
    let name = mq_test_name(suffix);
    // Defensive cleanup in case a prior run crashed.
    pmsg_cleanup(&name);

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

    // Spawn the notify binary with stdout piped.
    let mut child = Command::new(bin_exe)
        .arg(&name)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn notify binary failed");

    // Allow time for the child to open the queue and register the notification.
    std::thread::sleep(Duration::from_millis(200));

    // Send a message to trigger the notification.
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_send"))
        .args([&name, "hello"])
        .output()
        .expect("pmsg_send failed");
    assert!(
        out.status.success(),
        "pmsg_send: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Allow time for the notification to be delivered and printed.
    std::thread::sleep(Duration::from_millis(500));

    // Terminate the infinite-loop child, then collect its stdout.
    child.kill().ok();
    let child_out = child.wait_with_output().expect("wait_with_output failed");

    // Clean up the queue.
    pmsg_cleanup(&name);

    String::from_utf8_lossy(&child_out.stdout).into_owned()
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
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Second creation with -x should fail (EEXIST).
    let out = Command::new(env!("CARGO_BIN_EXE_pmsg_create"))
        .args(["-c", "-x", &name])
        .output()
        .expect("pmsg_create");
    assert!(!out.status.success(), "expected EEXIST on duplicate create");

    pmsg_unlink(&name);
}

// ── mq_notify_* integration tests ────────────────────────────────────────────

#[test]
fn test_mq_notify_sig_receives_message() {
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_sig"), "sig");
    assert!(stdout.contains("hello"), "mq_notify_sig stdout: {stdout:?}");
}

#[test]
fn test_mq_notify_siginfo_receives_message() {
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_siginfo"), "siginfo");
    assert!(
        stdout.contains("hello"),
        "mq_notify_siginfo stdout: {stdout:?}"
    );
}

#[test]
fn test_mq_notify_sigwaitinfo_receives_message() {
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_sigwaitinfo"), "sigwaitinfo");
    assert!(
        stdout.contains("hello"),
        "mq_notify_sigwaitinfo stdout: {stdout:?}"
    );
}

#[test]
fn test_mq_notify_thread_receives_message() {
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_thread"), "thread");
    assert!(
        stdout.contains("hello"),
        "mq_notify_thread stdout: {stdout:?}"
    );
}

#[test]
fn test_mq_notify_via_signal_receives_message() {
    // mq_notify_via_signal writes raw bytes + newline (no "priority=" prefix).
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_via_signal"), "via-signal");
    assert!(
        stdout.contains("hello"),
        "mq_notify_via_signal stdout: {stdout:?}"
    );
}

#[test]
fn test_mq_notify_via_thread_receives_message() {
    let stdout = run_notify_test(env!("CARGO_BIN_EXE_mq_notify_via_thread"), "via-thread");
    assert!(
        stdout.contains("hello"),
        "mq_notify_via_thread stdout: {stdout:?}"
    );
}
