/// Skip patterns for syscalls unavailable on the current kernel or without required privileges.
fn is_skip_error(stderr: &str) -> bool {
    // rustix formats errno as the OS message, e.g. "Function not implemented", "Operation not
    // permitted". Also accept the numeric "os error N" form as a fallback.
    stderr.contains("Function not implemented")
        || stderr.contains("Operation not permitted")
        || stderr.contains("not supported")
        || stderr.contains("os error 1")   // EPERM
        || stderr.contains("os error 38") // ENOSYS
}

#[test]
fn test_pidfd_open_self() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_pidfd_open"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if is_skip_error(&e) {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Opened pidfd"), "got: {s}");
    assert!(s.contains("SIGCONT"), "got: {s}");
}

#[test]
fn test_pidfd_getfd_self() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_pidfd_getfd"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if is_skip_error(&e) {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Duplicated fd"), "got: {s}");
}

#[test]
fn test_process_madvise_self() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_process_madvise"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if is_skip_error(&e) {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("process_madvise") || s.contains("MADV_COLD"),
        "got: {s}"
    );
}

#[test]
fn test_clone3_pidfd() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_clone3_pidfd"))
        .output()
        .unwrap();
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if is_skip_error(&e) {
            return;
        }
        panic!("{e}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Forked child"), "got: {s}");
    assert!(s.contains("exited"), "got: {s}");
}

#[test]
fn test_pidfd_send_signal() {
    use std::process::Stdio;
    use std::time::Duration;

    // Use the system `sleep` binary as a long-lived target that responds to SIGTERM
    // with default action (termination), which lets child.wait() return quickly.
    let mut child = std::process::Command::new("sleep")
        .arg("60")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("sleep failed to start");
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(50));

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_pidfd_send_signal"))
        .arg(pid.to_string())
        .arg("15") // SIGTERM — kills sleep via default action
        .output()
        .expect("pidfd_send_signal failed to run");

    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        if is_skip_error(&e) {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("pidfd_send_signal failed: {e}");
    }

    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("Sent signal 15") && s.contains(&pid.to_string()),
        "unexpected stdout: {s}"
    );

    // sleep(1) exits on SIGTERM by default; wait() returns promptly.
    let _ = child.wait();
}
