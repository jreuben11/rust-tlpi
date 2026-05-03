// ── free_and_sbrk ─────────────────────────────────────────────────────────────

#[test]
fn test_free_and_sbrk_runs() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_free_and_sbrk"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Initial program break"));
    assert!(s.contains("Heap grew by"));
}
