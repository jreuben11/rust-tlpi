use std::process::Command;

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
