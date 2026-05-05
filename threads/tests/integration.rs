use std::process::Command;

#[test]
fn simple_thread_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_simple_thread"))
        .output()
        .expect("simple_thread failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Hello world"), "stdout: {stdout}");
    assert!(stdout.contains("Message from main()"), "stdout: {stdout}");
    assert!(stdout.contains("Thread returned"), "stdout: {stdout}");
}

#[test]
fn thread_incr_outputs_glob() {
    // Race condition expected: just verify the binary runs and prints "glob =".
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr"))
        .arg("10000")
        .output()
        .expect("thread_incr failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob ="), "stdout: {stdout}");
}

#[test]
fn thread_incr_mutex_exact_count() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr_mutex"))
        .arg("100000")
        .output()
        .expect("thread_incr_mutex failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 200000"), "stdout: {stdout}");
}

#[test]
fn thread_incr_rwlock_exact_count() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr_rwlock"))
        .arg("100000")
        .output()
        .expect("thread_incr_rwlock failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 200000"), "stdout: {stdout}");
}

#[test]
fn thread_incr_spinlock_exact_count() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr_spinlock"))
        .arg("100000")
        .output()
        .expect("thread_incr_spinlock failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 200000"), "stdout: {stdout}");
}

#[test]
fn thread_incr_psem_exact_count() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_incr_psem_unnamed"))
        .arg("10000")
        .output()
        .expect("thread_incr_psem_unnamed failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 20000"), "stdout: {stdout}");
}

#[test]
fn thread_multijoin_reaps_all() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_multijoin"))
        .args(["0", "0", "0"])
        .output()
        .expect("thread_multijoin failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Reaped thread"), "stdout: {stdout}");
}

#[test]
fn thread_cancel_stops_thread() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_cancel"))
        .output()
        .expect("thread_cancel failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("New thread started"), "stdout: {stdout}");
    assert!(stdout.contains("Thread was stopped"), "stdout: {stdout}");
}

#[test]
fn thread_cleanup_cancel_path_runs_cleanup() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_cleanup"))
        .output()
        .expect("thread_cleanup failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("cleanup: freeing block"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("main:    thread was canceled"),
        "stdout: {stdout}"
    );
}

#[test]
fn thread_cleanup_signal_path_runs_cleanup() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_cleanup"))
        .arg("signal")
        .output()
        .expect("thread_cleanup failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("cleanup: freeing block"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("main:    thread terminated normally"),
        "stdout: {stdout}"
    );
}

#[test]
fn detached_attrib_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_detached_attrib"))
        .output()
        .expect("detached_attrib failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("handle dropped"), "stdout: {stdout}");
    assert!(stdout.contains("exiting"), "stdout: {stdout}");
}

#[test]
fn prod_condvar_consumes_all() {
    let out = Command::new(env!("CARGO_BIN_EXE_prod_condvar"))
        .arg("3")
        .output()
        .expect("prod_condvar failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("numConsumed=3"), "stdout: {stdout}");
}

#[test]
fn prod_no_condvar_consumes_all() {
    let out = Command::new(env!("CARGO_BIN_EXE_prod_no_condvar"))
        .arg("3")
        .output()
        .expect("prod_no_condvar failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("numConsumed=3"), "stdout: {stdout}");
}

#[test]
fn one_time_init_calls_once() {
    let out = Command::new(env!("CARGO_BIN_EXE_one_time_init"))
        .output()
        .expect("one_time_init failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // init_func must appear exactly once despite 4 call_once invocations.
    assert_eq!(
        stdout.matches("Called init_func()").count(),
        1,
        "stdout: {stdout}"
    );
    assert!(stdout.contains("First thread returned"), "stdout: {stdout}");
    assert!(
        stdout.contains("Second thread returned"),
        "stdout: {stdout}"
    );
}

#[test]
fn pthread_barrier_demo_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_pthread_barrier_demo"))
        .args(["1", "2"])
        .output()
        .expect("pthread_barrier_demo failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("passed barrier"), "stdout: {stdout}");
}

#[test]
fn strerror_thread_safe() {
    let out = Command::new(env!("CARGO_BIN_EXE_strerror"))
        .output()
        .expect("strerror failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("thread-safe"), "stdout: {stdout}");
}

#[test]
fn strerror_tsd_thread_safe() {
    let out = Command::new(env!("CARGO_BIN_EXE_strerror_tsd"))
        .output()
        .expect("strerror_tsd failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("per-thread"), "stdout: {stdout}");
}

#[test]
fn strerror_tls_thread_safe() {
    let out = Command::new(env!("CARGO_BIN_EXE_strerror_tls"))
        .output()
        .expect("strerror_tls failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("per-thread"), "stdout: {stdout}");
}

#[test]
fn strerror_test_passes() {
    let out = Command::new(env!("CARGO_BIN_EXE_strerror_test"))
        .output()
        .expect("strerror_test failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("thread-safe"), "stdout: {stdout}");
}

#[test]
fn thread_lock_speed_mutex_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_lock_speed"))
        .args(["mutex", "2", "1000"])
        .output()
        .expect("thread_lock_speed failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 2000"), "stdout: {stdout}");
}

#[test]
fn thread_lock_speed_atomic_runs() {
    let out = Command::new(env!("CARGO_BIN_EXE_thread_lock_speed"))
        .args(["atomic", "2", "1000"])
        .output()
        .expect("thread_lock_speed atomic failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("glob = 2000"), "stdout: {stdout}");
}

#[test]
fn futex_waitv_woken_by_thread() {
    let out = Command::new(env!("CARGO_BIN_EXE_futex_waitv"))
        .output()
        .expect("futex_waitv failed");
    assert!(out.status.success(), "status: {:?}", out.status);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("futex_waitv returned"), "stdout: {stdout}");
    assert!(stdout.contains("woken by futex[1]"), "stdout: {stdout}");
}
