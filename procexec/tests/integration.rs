use std::process::Command;

use tempfile::tempdir;

#[test]
fn fork_whos_on_first_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_fork_whos_on_first"))
        .arg("1")
        .output()
        .expect("fork_whos_on_first failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("0 child"), "stdout: {stdout}");
    assert!(stdout.contains("0 parent"), "stdout: {stdout}");
}

#[test]
fn fork_sig_sync_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_fork_sig_sync"))
        .output()
        .expect("fork_sig_sync failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("waiting for child signal"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("got signal from child"), "stdout: {stdout}");
}

#[test]
fn fork_stdio_buf_duplicates_buffered_output() {
    let out = Command::new(env!("CARGO_BIN_EXE_fork_stdio_buf"))
        .output()
        .expect("fork_stdio_buf failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // "Ciao" goes via write(2) — appears exactly once.
    assert_eq!(stdout.matches("Ciao").count(), 1, "stdout: {stdout}");
    // "Hello world" sits in a BufWriter — flushed by both parent and child.
    assert_eq!(stdout.matches("Hello world").count(), 2, "stdout: {stdout}");
}

#[test]
fn t_vfork_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_vfork"))
        .output()
        .expect("t_vfork failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Child executing"), "stdout: {stdout}");
    assert!(stdout.contains("istack=666"), "stdout: {stdout}");
}

#[test]
fn vfork_fd_test_confirms_fd_independence() {
    let out = Command::new(env!("CARGO_BIN_EXE_vfork_fd_test"))
        .output()
        .expect("vfork_fd_test failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("confirmed"),
        "expected 'confirmed' in stderr: {stderr}"
    );
}

#[test]
fn t_system_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_system"))
        .arg("echo hello from t_system")
        .output()
        .expect("t_system failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello from t_system"), "stdout: {stdout}");
    assert!(stdout.contains("exited, status=0"), "stdout: {stdout}");
}

#[test]
fn simple_system_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_simple_system"))
        .arg("echo hello from simple_system")
        .output()
        .expect("simple_system failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("hello from simple_system"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("status=0"), "stdout: {stdout}");
}

#[test]
fn system_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_system"))
        .arg("echo hello from system")
        .output()
        .expect("system failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello from system"), "stdout: {stdout}");
    assert!(stdout.contains("status=0"), "stdout: {stdout}");
}

#[test]
fn print_wait_status_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_print_wait_status"))
        .output()
        .expect("print_wait_status failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("exited, status=42"), "stdout: {stdout}");
    assert!(stdout.contains("killed by signal"), "stdout: {stdout}");
    assert!(stdout.contains("stopped by signal"), "stdout: {stdout}");
    assert!(stdout.contains("continued"), "stdout: {stdout}");
}

#[test]
fn multi_wait_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_multi_wait"))
        .args(["0", "0", "0"])
        .output()
        .expect("multi_wait failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("No more children"), "stdout: {stdout}");
}

#[test]
fn multi_sigchld_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_multi_SIGCHLD"))
        .args(["0", "0"])
        .output()
        .expect("multi_SIGCHLD failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("All 2 children terminated"),
        "stdout: {stdout}"
    );
}

#[test]
fn make_zombie_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_make_zombie"))
        .output()
        .expect("make_zombie failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("zombie"), "stdout: {stdout}");
    assert!(stdout.contains("reaped"), "stdout: {stdout}");
}

#[test]
fn orphan_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_orphan"))
        .arg("1") // parent sleeps 1s
        .output()
        .expect("orphan failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[parent] exiting"), "stdout: {stdout}");
}

#[test]
fn t_execl_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_execl"))
        .output()
        .expect("t_execl failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // After execv, printenv prints the modified USER value.
    assert!(stdout.contains("britta"), "stdout: {stdout}");
}

#[test]
fn t_execle_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_execle"))
        .output()
        .expect("t_execle failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("salut"), "stdout: {stdout}");
    assert!(stdout.contains("adieu"), "stdout: {stdout}");
}

#[test]
fn t_execlp_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_execlp"))
        .output()
        .expect("t_execlp failed");
    // execvp of echo always exits 0.
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello from execlp"), "stdout: {stdout}");
}

#[test]
fn execlp_path_search() {
    let out = Command::new(env!("CARGO_BIN_EXE_execlp"))
        .args(["echo", "hello", "from", "execlp"])
        .output()
        .expect("execlp failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello"), "stdout: {stdout}");
}

#[test]
fn necho_prints_argv() {
    let out = Command::new(env!("CARGO_BIN_EXE_necho_argv"))
        .args(["foo", "bar"])
        .output()
        .expect("necho failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("argv[1] = foo"), "stdout: {stdout}");
    assert!(stdout.contains("argv[2] = bar"), "stdout: {stdout}");
}

#[test]
fn t_fork_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_fork"))
        .output()
        .expect("t_fork failed");
    assert!(out.status.success(), "t_fork: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("[parent]"), "stdout: {stdout}");
    assert!(stdout.contains("[child]"), "stdout: {stdout}");
}

#[test]
fn child_status_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_child_status"))
        .output()
        .expect("child_status failed");
    assert!(out.status.success(), "child_status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("exited with status 42"), "stdout: {stdout}");
    assert!(stdout.contains("killed by signal"), "stdout: {stdout}");
}

#[test]
fn t_execve_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_execve"))
        .output()
        .expect("t_execve failed");
    assert!(out.status.success(), "t_execve: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("hello"), "stdout: {stdout}");
}

#[test]
fn envargs_no_args() {
    let out = Command::new(env!("CARGO_BIN_EXE_envargs"))
        .output()
        .expect("envargs failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Arguments"), "stdout: {stdout}");
}

#[test]
fn envargs_with_args() {
    let out = Command::new(env!("CARGO_BIN_EXE_envargs"))
        .args(["foo", "bar"])
        .output()
        .expect("envargs failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("argv[1] = foo"), "stdout: {stdout}");
    assert!(stdout.contains("argv[2] = bar"), "stdout: {stdout}");
}

#[test]
fn fork_file_sharing_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_fork_file_sharing"))
        .output()
        .expect("fork_file_sharing failed");
    assert!(out.status.success(), "fork_file_sharing: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("confirmed"), "stdout: {stdout}");
}

#[test]
fn exit_handlers_normal_drop() {
    let out = Command::new(env!("CARGO_BIN_EXE_exit_handlers"))
        .output()
        .expect("exit_handlers failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Handlers are dropped in LIFO order: third, second, first.
    let pos_third = stdout
        .find("exit handler 'third' called")
        .expect("missing third");
    let pos_second = stdout
        .find("exit handler 'second' called")
        .expect("missing second");
    let pos_first = stdout
        .find("exit handler 'first' called")
        .expect("missing first");
    assert!(
        pos_third < pos_second && pos_second < pos_first,
        "wrong LIFO order: {stdout}"
    );
}

#[test]
fn exit_handlers_no_drop_skips_handlers() {
    let out = Command::new(env!("CARGO_BIN_EXE_exit_handlers"))
        .arg("--no-drop")
        .output()
        .expect("exit_handlers --no-drop failed");
    // std::process::exit(2) → exit code 2, no Drop runs.
    assert_eq!(
        out.status.code(),
        Some(2),
        "expected exit code 2: {:?}",
        out.status
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    // "exit handler 'N' called" messages must NOT appear when Drop is skipped.
    assert!(
        !stdout.contains("exit handler 'first' called"),
        "unexpected handler output: {stdout}"
    );
}

#[test]
fn footprint_isolates_child_allocation() {
    let out = Command::new(env!("CARGO_BIN_EXE_footprint"))
        .output()
        .expect("footprint failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Parent VmRSS before fork"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("Child  VmRSS"), "stdout: {stdout}");
    assert!(
        stdout.contains("Parent VmRSS after  wait"),
        "stdout: {stdout}"
    );
}

#[test]
fn pdeath_signal_child_receives_signal() {
    let out = Command::new(env!("CARGO_BIN_EXE_pdeath_signal"))
        .output()
        .expect("pdeath_signal failed");
    // Parent exits with code 0 (process::exit(0)).
    assert_eq!(out.status.code(), Some(0), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("[child] received parent-death signal (SIGUSR1)"),
        "stdout: {stdout}"
    );
}

#[test]
fn demo_clone_no_vm_isolates_write() {
    let out = Command::new(env!("CARGO_BIN_EXE_demo_clone"))
        .output()
        .expect("demo_clone failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Child:"), "stdout: {stdout}");
    // Without CLONE_VM, child's store is isolated: parent sees SHARED=0.
    assert!(stdout.contains("no CLONE_VM"), "stdout: {stdout}");
}

#[test]
fn demo_clone_with_vm_shares_write() {
    let out = Command::new(env!("CARGO_BIN_EXE_demo_clone"))
        .arg("v")
        .output()
        .expect("demo_clone v failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // With CLONE_VM, child's store is visible: parent sees SHARED=42.
    assert!(stdout.contains("CLONE_VM"), "stdout: {stdout}");
    assert!(stdout.contains("SHARED=42"), "stdout: {stdout}");
}

// ── acct_on ───────────────────────────────────────────────────────────────────

#[test]
#[ignore = "requires CAP_SYS_PACCT; run with TLPI_ALLOW_DESTRUCTIVE=1 in a privileged container"]
fn test_acct_on_enable_then_disable() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run with CAP_SYS_PACCT"
    );

    let dir = tempdir().unwrap();
    let log = dir.path().join("acct.log");

    // Enable process accounting to the temp file.
    let out = Command::new(env!("CARGO_BIN_EXE_acct_on"))
        .arg(log.to_str().unwrap())
        .output()
        .expect("acct_on enable");
    assert!(
        out.status.success(),
        "enable: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Process accounting enabled"),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );

    // Disable process accounting.
    let out = Command::new(env!("CARGO_BIN_EXE_acct_on"))
        .output()
        .expect("acct_on disable");
    assert!(
        out.status.success(),
        "disable: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Process accounting disabled"),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}
