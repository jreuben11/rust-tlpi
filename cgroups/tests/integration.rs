use std::process::Command;

// ── view_v2_cgroups ───────────────────────────────────────────────────────────

#[test]
fn test_view_v2_cgroups_runs() {
    // /sys/fs/cgroup is available in containers on modern kernels (cgroup v2).
    let cgroup_root = "/sys/fs/cgroup";
    if !std::path::Path::new(cgroup_root).exists() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_view_v2_cgroups"))
        .arg(cgroup_root)
        .output()
        .expect("view_v2_cgroups failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Output is cgroup directory paths, one per line.
    assert!(
        !out.stdout.is_empty(),
        "expected at least root cgroup in output"
    );
}

// ── psi_monitor ───────────────────────────────────────────────────────────────

#[test]
fn test_psi_monitor_reads_cpu_pressure() {
    // PSI files are only present if the kernel was built with CONFIG_PSI.
    let cpu_pressure = "/sys/fs/cgroup/cpu.pressure";
    if !std::path::Path::new(cpu_pressure).exists() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_psi_monitor"))
        .arg("/sys/fs/cgroup")
        .output()
        .expect("psi_monitor failed");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("pressure") || s.contains("avg"), "stdout: {s}");
}
