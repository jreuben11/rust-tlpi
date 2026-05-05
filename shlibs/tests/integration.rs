use std::process::Command;

const LIBM: &str = "/usr/lib/x86_64-linux-gnu/libm.so.6";

fn libm_available() -> bool {
    std::path::Path::new(LIBM).exists()
}

// ── dynload ───────────────────────────────────────────────────────────────────

#[test]
fn test_dynload_cos_zero() {
    if !libm_available() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_dynload"))
        .args([LIBM, "cos", "0.0"])
        .output()
        .expect("dynload failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    // cos(0) = 1; the output contains the numeric result.
    assert!(s.contains('1'), "stdout: {s}");
}

// ── elf_inspect ───────────────────────────────────────────────────────────────

#[test]
fn test_elf_inspect_libm_dynamic_section() {
    if !libm_available() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_elf_inspect"))
        .arg(LIBM)
        .output()
        .expect("elf_inspect failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    // The .dynamic section of libm must list at least one DT_NEEDED dependency.
    assert!(
        s.contains("DT_NEEDED") || s.contains("NEEDED"),
        "stdout: {s}"
    );
}

// ── sym_versions ──────────────────────────────────────────────────────────────

#[test]
fn test_sym_versions_ls() {
    let ls_path = "/bin/ls";
    if !std::path::Path::new(ls_path).exists() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_sym_versions"))
        .arg(ls_path)
        .output()
        .expect("sym_versions failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    // /bin/ls links against libc and requires at least one versioned symbol.
    assert!(s.contains("GLIBC") || s.contains("needs"), "stdout: {s}");
}

// ── prog ──────────────────────────────────────────────────────────────────────

#[test]
fn test_prog_loads_mod1_and_mod2() {
    // nextest builds cdylib workspace members alongside binaries; the .so files
    // land in the same target directory as the `prog` binary.
    let prog_path = std::path::PathBuf::from(env!("CARGO_BIN_EXE_prog"));
    let libdir = prog_path.parent().expect("prog has a parent dir");

    // Skip gracefully if the shared libraries have not been built yet.
    if !libdir.join("libmod1.so").exists() || !libdir.join("libmod2.so").exists() {
        eprintln!(
            "Skipping test_prog_loads_mod1_and_mod2: .so files not found in {}",
            libdir.display()
        );
        return;
    }

    let out = Command::new(&prog_path)
        .arg(libdir.to_str().unwrap())
        .output()
        .expect("prog");
    assert!(
        out.status.success(),
        "exit: {:?}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Calling x1"), "stdout: {s}");
    assert!(s.contains("Calling x2"), "stdout: {s}");
    assert!(s.contains("Libraries unloaded"), "stdout: {s}");
}
