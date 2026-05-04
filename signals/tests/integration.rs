use std::process::Command;

#[test]
fn ouch_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_ouch"))
        .output()
        .expect("ouch failed");
    assert!(
        out.status.success(),
        "ouch exited non-zero: {:?}",
        out.status
    );
}

#[test]
fn intquit_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_intquit"))
        .output()
        .expect("intquit failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("INT=1"), "expected INT=1 in: {stdout}");
    assert!(stdout.contains("QUIT=1"), "expected QUIT=1 in: {stdout}");
}

#[test]
fn catch_rtsigs_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_catch_rtsigs"))
        .output()
        .expect("catch_rtsigs failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("SIGRTMIN=3"),
        "expected SIGRTMIN=3 in: {stdout}"
    );
}

#[test]
fn t_sigwaitinfo_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_sigwaitinfo"))
        .output()
        .expect("t_sigwaitinfo failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("sigwaitinfo returned signal"),
        "stdout: {stdout}"
    );
}

#[test]
fn t_sigsuspend_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_sigsuspend"))
        .output()
        .expect("t_sigsuspend failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("got_sigusr1=true"), "stdout: {stdout}");
}

#[test]
fn signalfd_sigval_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_signalfd_sigval"))
        .output()
        .expect("signalfd_sigval failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Read signal"), "stdout: {stdout}");
}

#[test]
fn t_kill_usage() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_kill"))
        .output()
        .expect("t_kill failed");
    // Expects 3 args; exits non-zero when called with no args.
    assert!(!out.status.success());
}

#[test]
fn sig_receiver_sleeps_and_exits() {
    // With sleep=0 the process waits for SIGTERM — send it ourselves.
    let mut child = Command::new(env!("CARGO_BIN_EXE_sig_receiver"))
        .arg("1") // sleep 1 second then exit
        .spawn()
        .expect("sig_receiver failed to start");
    let status = child.wait().expect("wait failed");
    assert!(status.success());
}

#[test]
fn signal_demo_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_signal"))
        .output()
        .expect("signal failed");
    assert!(out.status.success(), "signal exited {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("sigaction() demo"),
        "expected sigaction demo in: {stdout}"
    );
}

#[test]
fn signal_functions_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_signal_functions"))
        .output()
        .expect("signal_functions failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("count=3"), "expected count=3 in: {stdout}");
}

#[test]
fn ignore_pending_sig_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_ignore_pending_sig"))
        .output()
        .expect("ignore_pending_sig failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("pending signal was discarded"),
        "stdout: {stdout}"
    );
}

#[test]
fn nonreentrant_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_nonreentrant"))
        .output()
        .expect("nonreentrant failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("handler_called=true"), "stdout: {stdout}");
}

#[test]
fn sigmask_longjmp_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_sigmask_longjmp"))
        .output()
        .expect("sigmask_longjmp failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("SIGUSR1 blocked=false"), "stdout: {stdout}");
}

#[test]
fn siginterrupt_eintr_path() {
    // Without SA_RESTART the alarm interrupts read(2) with EINTR.
    let out = Command::new(env!("CARGO_BIN_EXE_siginterrupt"))
        .output()
        .expect("siginterrupt failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("EINTR"),
        "expected EINTR without SA_RESTART, stdout: {stdout}"
    );
}

#[test]
fn t_sigaltstack_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_t_sigaltstack"))
        .output()
        .expect("t_sigaltstack failed");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("alternate stack"), "stdout: {stdout}");
}
