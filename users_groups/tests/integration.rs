use std::process::Command;

#[test]
fn ugid_functions_known_user() {
    let out = Command::new(env!("CARGO_BIN_EXE_ugid_functions"))
        .arg("root")
        .output()
        .expect("ugid_functions failed");
    assert!(out.status.success(), "ugid_functions: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("UID 0"), "stdout: {stdout}");
}

#[test]
fn ugid_functions_with_groupname() {
    let out = Command::new(env!("CARGO_BIN_EXE_ugid_functions"))
        .args(["root", "root"])
        .output()
        .expect("ugid_functions failed");
    assert!(out.status.success(), "ugid_functions: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("UID 0"), "stdout: {stdout}");
    assert!(stdout.contains("GID"), "stdout: {stdout}");
}

#[test]
fn ugid_functions_unknown_user() {
    let out = Command::new(env!("CARGO_BIN_EXE_ugid_functions"))
        .arg("__tlpi_no_such_user__")
        .output()
        .expect("ugid_functions failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("not found"), "stdout: {stdout}");
}

#[test]
fn ugid_functions_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_ugid_functions"))
        .output()
        .expect("ugid_functions");
    assert!(!out.status.success());
}

#[test]
fn t_getpwnam_r_root() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_getpwnam_r"))
        .arg("root")
        .output()
        .expect("t_getpwnam_r failed");
    assert!(out.status.success(), "t_getpwnam_r: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("name=root"), "stdout: {stdout}");
}

#[test]
fn t_getpwent_lists_root() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_getpwent"))
        .output()
        .expect("t_getpwent failed");
    assert!(out.status.success(), "t_getpwent: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("root"), "stdout: {stdout}");
}
