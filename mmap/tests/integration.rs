use tempfile::tempdir;

#[test]
fn test_mmcopy_roundtrip() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src.bin");
    let dst = dir.path().join("dst.bin");
    let data = b"mmap copy test data";
    std::fs::write(&src, data).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mmcopy"))
        .args([src.to_str().unwrap(), dst.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read(&dst).unwrap(), data);
}

#[test]
fn test_mmcat_outputs_file_contents() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("test.txt");
    std::fs::write(&f, b"hello mmap\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mmcat"))
        .arg(f.to_str().unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"hello mmap\n");
}

#[test]
fn test_t_mmap_write_and_read_back() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("mmap.dat");
    // Write 'Z' x 64 via mmap.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_mmap"))
        .args([f.to_str().unwrap(), "64", "w"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let content = std::fs::read(&f).unwrap();
    assert_eq!(content.len(), 64);
    assert!(content.iter().all(|&b| b == b'Z'));
}

#[test]
fn test_anon_mmap_fork_shares_memory() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_anon_mmap"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Child wrote 99"));
    assert!(s.contains("Parent reads: 99"));
}
