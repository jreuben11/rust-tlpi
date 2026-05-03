// ── t_mprotect ────────────────────────────────────────────────────────────────

#[test]
fn test_t_mprotect_upgrades_permissions() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_t_mprotect"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("wrote 42"));
}

// ── memlock ───────────────────────────────────────────────────────────────────

#[test]
fn test_memlock_locks_and_unlocks() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_memlock"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("mlock"));
    assert!(s.contains("munlock"));
}

// ── madvise_dontneed ──────────────────────────────────────────────────────────

#[test]
fn test_madvise_dontneed_zeroes_page() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_madvise_dontneed"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("0xab"));
    assert!(s.contains("0x00"));
}
