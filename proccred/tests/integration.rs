use std::process::Command;

#[test]
fn idshow_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_idshow"))
        .output()
        .expect("idshow failed");
    assert!(out.status.success(), "idshow: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("UID="), "stdout: {stdout}");
    assert!(stdout.contains("GID="), "stdout: {stdout}");
}
