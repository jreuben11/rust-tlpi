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

// ── mix23io ───────────────────────────────────────────────────────────────────

#[test]
fn test_mix23io_shows_buffering_hazard() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("mix23.dat");
    // BufReader capacity=20 reads 20 bytes ahead; raw fd read then starts at byte 20.
    std::fs::write(&f, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcd").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mix23io"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("BufReader read"), "stdout: {s}");
    assert!(s.contains("Raw fd read"), "stdout: {s}");
    assert!(s.contains("Underlying fd offset"), "stdout: {s}");
}

// ── mix23_linebuff ────────────────────────────────────────────────────────────

#[test]
fn test_mix23_linebuff_demonstrates_modes() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("linebuff.dat");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mix23_linebuff"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("BufWriter"), "stdout: {s}");
    assert!(s.contains("LineWriter"), "stdout: {s}");
}
