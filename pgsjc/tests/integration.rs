//! Integration tests for pgsjc binaries.
//!
//! All tests that fork processes or manipulate process groups are guarded
//! with `TLPI_ALLOW_DESTRUCTIVE` since they affect the process table.

#[test]
#[ignore = "forks and calls setsid; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_t_setsid_child_gets_new_session() {
    use nix::unistd::{ForkResult, fork, getsid, setsid};

    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 to run this test"
    );

    // SAFETY: test process is single-threaded at this point.
    let result = unsafe { fork() }.expect("fork");
    match result {
        ForkResult::Parent { child } => {
            nix::sys::wait::waitpid(child, None).expect("waitpid");
        }
        ForkResult::Child => {
            setsid().expect("setsid");
            let pid = nix::unistd::getpid();
            let sid = getsid(None).expect("getsid");
            // In a new session, SID == PID.
            assert_eq!(sid, pid);
            // SAFETY: _exit avoids running atexit handlers in the test child.
            unsafe { libc::_exit(0) };
        }
    }
}

#[test]
#[ignore = "forks and sleeps 3 s; set TLPI_ALLOW_DESTRUCTIVE=1"]
fn test_orphaned_pgrp_sighup_parent_exits() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 to run this test"
    );

    // Smoke-test: run the binary with `p` args so children use alarm(60) and
    // we don't hang. The parent exits after 3 s, orphaning the children.
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_orphaned_pgrp_SIGHUP"))
        .args(["p", "p"])
        .status()
        .expect("spawn orphaned_pgrp_SIGHUP");

    assert!(status.success());
}
