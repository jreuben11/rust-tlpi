use std::process::{Command, Stdio};
use std::time::Duration;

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
fn t_kill_sends_sigterm() {
    // Spawn sig_receiver with a long sleep so it won't exit naturally.
    let mut child = Command::new(env!("CARGO_BIN_EXE_sig_receiver"))
        .arg("60")
        .stdout(Stdio::null())
        .spawn()
        .expect("sig_receiver failed to start");
    let pid = child.id();
    // Give the receiver time to install signal handlers before we send.
    std::thread::sleep(Duration::from_millis(50));

    // t_kill sends SIGTERM (15) to the child.
    let status = Command::new(env!("CARGO_BIN_EXE_t_kill"))
        .arg(pid.to_string())
        .arg("15")
        .status()
        .expect("t_kill failed");
    assert!(status.success(), "t_kill exited {status:?}");

    // sig_receiver overrides SIGTERM with a flag-setting handler, so the
    // process is still alive; SIGKILL is uncatchable and cleans up immediately.
    let _ = child.kill();
    let _ = child.wait();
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

#[test]
fn sig_sender_sends_and_terminates_receiver() {
    // sig_receiver with sleep=1 exits naturally after 1s; the SIGTERM from
    // sig_sender merely interrupts the sleep, but the process exits cleanly.
    let mut child = Command::new(env!("CARGO_BIN_EXE_sig_receiver"))
        .arg("1")
        .stdout(Stdio::null())
        .spawn()
        .expect("sig_receiver failed to start");
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(50));

    // Send 3 x SIGUSR1 (sig-num 10) then SIGTERM.
    let out = Command::new(env!("CARGO_BIN_EXE_sig_sender"))
        .arg(pid.to_string())
        .arg("3")
        .arg("10")
        .output()
        .expect("sig_sender failed");
    assert!(
        out.status.success(),
        "sig_sender exited {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Sending 3 x SIGUSR1"),
        "unexpected stdout: {stdout}"
    );
    assert!(
        stdout.contains("Done. Sent SIGTERM."),
        "unexpected stdout: {stdout}"
    );

    // Wait for receiver to exit (natural 1s sleep).
    let _ = child.wait();
}

#[test]
fn t_sigqueue_queues_signal_to_receiver() {
    // sig_receiver with sleep=1 exits after 1s regardless of incoming signals.
    let mut child = Command::new(env!("CARGO_BIN_EXE_sig_receiver"))
        .arg("1")
        .stdout(Stdio::null())
        .spawn()
        .expect("sig_receiver failed to start");
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(50));

    // Queue SIGUSR1 (sig-num 10) with data value 42.
    let out = Command::new(env!("CARGO_BIN_EXE_t_sigqueue"))
        .arg(pid.to_string())
        .arg("10")
        .arg("42")
        .output()
        .expect("t_sigqueue failed");
    assert!(
        out.status.success(),
        "t_sigqueue exited {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Sending signal 10 with data 42"),
        "unexpected stdout: {stdout}"
    );
    assert!(
        stdout.contains("sigqueue succeeded"),
        "unexpected stdout: {stdout}"
    );

    // Wait for receiver to exit naturally (after its 1s sleep).
    let _ = child.wait();
}
