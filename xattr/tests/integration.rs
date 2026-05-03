use tempfile::tempdir;

#[test]
fn test_setxattr_getxattr_roundtrip() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("xattr_test.txt");
    std::fs::write(&f, b"data").unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_setxattr"))
        .args([f.to_str().unwrap(), "user.test", "hello"])
        .output()
        .unwrap();

    // xattr requires filesystem support; skip if not available.
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("EOPNOTSUPP") || err.contains("not supported") {
            return;
        }
        panic!("{err}");
    }
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Got user.test="));
    assert!(s.contains("hello"));
}

#[test]
fn test_xattr_view_empty() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("no_xattr.txt");
    std::fs::write(&f, b"x").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_xattr_view"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
