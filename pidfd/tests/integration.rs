/// Skip patterns for syscalls unavailable on the current kernel or without required privileges.
fn is_skip_error(stderr: &str) -> bool {
    // rustix formats errno as the OS message, e.g. "Function not implemented", "Operation not
    // permitted". Also accept the numeric "os error N" form as a fallback.
    stderr.contains("Function not implemented")
        || stderr.contains("Operation not permitted")
        || stderr.contains("not supported")
        || stderr.contains("os error 1")   // EPERM
        || stderr.contains("os error 38")  // ENOSYS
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
