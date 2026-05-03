use tempfile::tempdir;

#[test]
fn test_copy_buffered_roundtrip() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src.dat");
    let dst = dir.path().join("dst.dat");
    std::fs::write(&src, b"hello buffered world\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_copy_buf"))
        .args([src.to_str().unwrap(), dst.to_str().unwrap(), "buf"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read(&dst).unwrap(), b"hello buffered world\n");
}

#[test]
fn test_copy_raw_roundtrip() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src.dat");
    let dst = dir.path().join("dst.dat");
    std::fs::write(&src, b"hello raw world\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_copy_buf"))
        .args([src.to_str().unwrap(), dst.to_str().unwrap(), "raw"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read(&dst).unwrap(), b"hello raw world\n");
}

#[test]
fn test_write_bytes_produces_correct_size() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("wb.dat");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_write_bytes"))
        .args([f.to_str().unwrap(), "4096", "512"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::metadata(&f).unwrap().len(), 4096);
}
