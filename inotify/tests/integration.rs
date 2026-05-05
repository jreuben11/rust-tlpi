use std::process::Command;
use std::time::Duration;

use tempfile::tempdir;

// ── demo_inotify ──────────────────────────────────────────────────────────────

#[test]
fn test_demo_inotify_detects_create() {
    let dir = tempdir().unwrap();
    let dir_path = dir.path().to_str().unwrap().to_string();

    // Spawn demo_inotify watching the temp dir, exit after 1 read batch.
    let child = Command::new(env!("CARGO_BIN_EXE_demo_inotify"))
        .args(["-n", "1", &dir_path])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn demo_inotify");

    // Give it a moment to register the watch.
    std::thread::sleep(Duration::from_millis(100));

    // Trigger an IN_CREATE event.
    std::fs::write(dir.path().join("trigger.txt"), b"hello").unwrap();

    let out = child.wait_with_output().expect("wait demo_inotify");
    assert!(out.status.success(), "status: {:?}", out.status);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Watching"), "stdout: {s}");
    assert!(s.contains("IN_CREATE"), "stdout: {s}");
}

// ── inotify_dtree ─────────────────────────────────────────────────────────────

#[test]
fn test_inotify_dtree_watches_subtree() {
    let dir = tempdir().unwrap();
    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();

    let dir_path = dir.path().to_str().unwrap().to_string();

    let child = Command::new(env!("CARGO_BIN_EXE_inotify_dtree"))
        .args(["-n", "1", &dir_path])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn inotify_dtree");

    std::thread::sleep(Duration::from_millis(100));

    // Trigger an event in the subdirectory.
    std::fs::write(sub.join("file.txt"), b"data").unwrap();

    let out = child.wait_with_output().expect("wait inotify_dtree");
    assert!(out.status.success(), "status: {:?}", out.status);
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Watching subtree"), "stdout: {s}");
}

// ── rand_dtree ────────────────────────────────────────────────────────────────

#[test]
fn test_rand_dtree_runs_operations() {
    let dir = tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rand_dtree"))
        .args([dir.path().to_str().unwrap(), "6", "0"])
        .output()
        .expect("rand_dtree");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("operations on"), "stdout: {s}");
}

// ── dnotify ───────────────────────────────────────────────────────────────────

#[test]
fn test_dnotify_exits_with_usage_when_no_args() {
    let out = Command::new(env!("CARGO_BIN_EXE_dnotify"))
        .output()
        .expect("dnotify");
    assert!(!out.status.success(), "expected failure without args");
}

#[test]
fn test_dnotify_receives_directory_change_event() {
    let dir = tempdir().unwrap();
    let dir_path = dir.path().to_str().unwrap().to_string();

    // Spawn dnotify watching the temp dir; it loops indefinitely on pause().
    let mut child = Command::new(env!("CARGO_BIN_EXE_dnotify"))
        .arg(&dir_path)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn dnotify");

    // Give dnotify time to open the dir fd and install the F_NOTIFY watch.
    std::thread::sleep(Duration::from_millis(150));

    // Trigger DN_CREATE → SIGIO in the watched directory.
    std::fs::write(dir.path().join("trigger.txt"), b"x").unwrap();

    // Wait for SIGIO to be delivered and printed before we kill the process.
    std::thread::sleep(Duration::from_millis(300));

    // SIGKILL terminates the infinite pause() loop; stdout already has our lines.
    child.kill().expect("kill dnotify");
    let out = child.wait_with_output().expect("wait_with_output");

    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Watching"), "expected 'Watching' in stdout: {s}");
    assert!(
        s.contains("directory change event received"),
        "expected dnotify event in stdout: {s}"
    );
}

// ── fanotify ─────────────────────────────────────────────────────────────────

#[test]
#[ignore = "requires CAP_SYS_ADMIN; run with TLPI_ALLOW_DESTRUCTIVE=1 in a privileged container"]
fn test_fanotify_basic_monitors_mount() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run with CAP_SYS_ADMIN"
    );
    let dir = tempdir().unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_fanotify_basic"))
        .args(["-n", "1", dir.path().to_str().unwrap()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("fanotify_basic");
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(dir.path().join("t.txt"), b"x").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Monitoring"), "stdout: {s}");
}

#[test]
#[ignore = "requires CAP_SYS_ADMIN; run with TLPI_ALLOW_DESTRUCTIVE=1 in a privileged container"]
fn test_fanotify_pidfd_monitors_mount() {
    assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok());
    let dir = tempdir().unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_fanotify_pidfd"))
        .args(["-n", "1", dir.path().to_str().unwrap()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("fanotify_pidfd");
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(dir.path().join("t.txt"), b"x").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
}

#[test]
#[ignore = "requires CAP_SYS_ADMIN + kernel 5.16; run with TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_fanotify_errors_monitors_mount() {
    assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok());
    // overlayfs (Docker's default) doesn't support FAN_FS_ERROR; use /dev/shm (tmpfs).
    // -n 0: exit immediately after setup — FAN_FS_ERROR events require real fs errors;
    // we can only verify that fanotify_init + fanotify_mark succeed without blocking.
    let out = Command::new(env!("CARGO_BIN_EXE_fanotify_errors"))
        .args(["-n", "0", "/dev/shm"])
        .output()
        .expect("fanotify_errors");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
#[ignore = "requires CAP_SYS_ADMIN + kernel 5.17; run with TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_fanotify_rename_monitors_mount() {
    assert!(std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok());
    // overlayfs (Docker's default) doesn't support FAN_RENAME; use a tmpfs dir under /dev/shm.
    let dir = tempfile::Builder::new().tempdir_in("/dev/shm").unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_fanotify_rename"))
        .args(["-n", "1", dir.path().to_str().unwrap()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("fanotify_rename");
    std::thread::sleep(Duration::from_millis(100));
    let src = dir.path().join("a.txt");
    let dst = dir.path().join("b.txt");
    std::fs::write(&src, b"x").unwrap();
    std::fs::rename(&src, &dst).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
}
