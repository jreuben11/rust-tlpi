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
