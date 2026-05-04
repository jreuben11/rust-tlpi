use std::process::Command;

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
    assert!(stdout.contains("waiting for child signal"), "stdout: {stdout}");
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
    assert_eq!(
        stdout.matches("Hello world").count(),
        2,
        "stdout: {stdout}"
    );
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
    assert!(stdout.contains("hello from simple_system"), "stdout: {stdout}");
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
    assert!(stdout.contains("All 2 children terminated"), "stdout: {stdout}");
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
    // execvp of printenv should succeed; USER may be empty in CI but printenv
    // exits 0 even when the variable is unset.
    assert!(out.status.success(), "status: {:?}", out.status);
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
    let out = Command::new(env!("CARGO_BIN_EXE_necho"))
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
