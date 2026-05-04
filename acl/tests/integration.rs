use tempfile::tempdir;

fn skip_if_no_acl_support(path: &std::path::Path) -> bool {
    use posix_acl::PosixACL;
    PosixACL::read_acl(path.to_str().unwrap()).is_err()
}

#[test]
fn test_acl_view_shows_entries() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("test.txt");
    std::fs::write(&f, b"data").unwrap();

    if skip_if_no_acl_support(&f) {
        return;
    }

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_acl_view"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("user::"), "Expected user:: entry, got: {s}");
    assert!(s.contains("group::"), "Expected group:: entry, got: {s}");
    assert!(s.contains("other::"), "Expected other:: entry, got: {s}");
}

#[test]
fn test_acl_update_adds_entry() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("update_test.txt");
    std::fs::write(&f, b"data").unwrap();

    if skip_if_no_acl_support(&f) {
        return;
    }

    // Add a named-user ACL entry for uid 0 with read permission (4).
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_acl_update"))
        .args([f.to_str().unwrap(), "0", "4"])
        .output()
        .unwrap();

    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("user:0="),
        "Expected user:0 entry update, got: {s}"
    );

    // View to verify.
    let view = std::process::Command::new(env!("CARGO_BIN_EXE_acl_view"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    let vs = String::from_utf8_lossy(&view.stdout);
    assert!(
        vs.contains("user:0:"),
        "Expected user:0 in ACL view, got: {vs}"
    );
}
