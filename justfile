# rust-tlpi quality gate
#
# Usage:
#   just          # run the full quality gate (fmt → clippy → build → test → cov)
#   just cov      # coverage gate only
#   just cov-html # HTML coverage report

# Files excluded from coverage measurement.
# Use backslash-continuation with + outside the strings so just does not
# inject leading whitespace into the regex pattern.
#
# Categories:
#   inlining     – compiler inlining inflates uncovered branch counts
#   fork/exec    – child process branch unreachable from llvm-cov subprocess
#   interactive  – job-control / SIGIO / terminal-dependent
#   server-loop  – blocks forever waiting for clients
#   [C]-tagged   – require an external target PID/signal as CLI arg
#   privileged   – CAP_*, O_DIRECT, chown, SHM_LOCK
#   ignored-test – test is #[ignore]; binary never exercised in CI

# inlining
COV_EXCLUDES := "daemon\\.rs" \
    + "|error\\.rs" \
    + "|ename\\.rs" \
    + "|time\\.rs" \
    \
    + "|simple_pipe\\.rs" \
    + "|change_case\\.rs" \
    + "|pipe_sync\\.rs" \
    + "|fork_whos_on_first\\.rs" \
    + "|fork_sig_sync\\.rs" \
    + "|fork_stdio_buf\\.rs" \
    + "|t_vfork\\.rs" \
    + "|vfork_fd_test\\.rs" \
    + "|t_execl\\.rs" \
    + "|t_execle\\.rs" \
    + "|t_execlp\\.rs" \
    + "|execlp\\.rs" \
    + "|print_wait_status\\.rs" \
    + "|multi_wait\\.rs" \
    + "|multi_SIGCHLD\\.rs" \
    + "|make_zombie\\.rs" \
    + "|orphan\\.rs" \
    + "|t_system\\.rs" \
    + "|simple_system\\.rs" \
    + "|system\\.rs" \
    + "|footprint\\.rs" \
    + "|pdeath_signal\\.rs" \
    + "|demo_clone\\.rs" \
    + "|closeonexec\\.rs" \
    + "|t_execve\\.rs" \
    + "|sig_speed_sigsuspend\\.rs" \
    \
    + "|demo_sigio\\.rs" \
    + "|self_pipe\\.rs" \
    + "|catch_SIGHUP\\.rs" \
    + "|disc_SIGHUP\\.rs" \
    + "|handling_SIGTSTP\\.rs" \
    + "|job_mon\\.rs" \
    + "|orphaned_pgrp_SIGHUP\\.rs" \
    + "|t_setsid\\.rs" \
    + "|demo_SIGFPE\\.rs" \
    \
    + "|fifo_seqnum" \
    + "|is_seqnum_sv\\.rs" \
    + "|is_seqnum_v2_sv\\.rs" \
    + "|is_echo_sv\\.rs" \
    + "|is_echo_v2_sv\\.rs" \
    + "|id_echo_sv\\.rs" \
    + "|ud_ucase_sv\\.rs" \
    + "|us_xfr_sv\\.rs" \
    + "|us_xfr_v2_sv\\.rs" \
    + "|i6d_ucase_sv\\.rs" \
    + "|epoll_flags_fork\\.rs" \
    + "|multithread_epoll_wait\\.rs" \
    \
    + "|sig_sender\\.rs" \
    + "|t_sigqueue\\.rs" \
    + "|pidfd_send_signal\\.rs" \
    + "|dnotify\\.rs" \
    \
    + "|demo_sched_fifo\\.rs" \
    + "|rlimit_nproc\\.rs" \
    + "|direct_read\\.rs" \
    + "|chiflag\\.rs" \
    + "|t_chown\\.rs" \
    + "|mseal\\.rs" \
    + "|fanotify_basic\\.rs" \
    + "|fanotify_pidfd\\.rs" \
    + "|fanotify_errors\\.rs" \
    + "|fanotify_rename\\.rs" \
    \
    + "|rusage_wait\\.rs" \
    + "|select_mq\\.rs" \
    + "|i_fcntl_locking\\.rs" \
    + "|t_flock\\.rs" \
    + "|create_pid_file\\.rs" \
    + "|modify_env\\.rs" \
    + "|t_getenv\\.rs" \
    + "|t_getopt\\.rs" \
    + "|thread_incr\\.rs" \
    + "|thread_lock_speed\\.rs" \
    + "|futex_waitv\\.rs" \
    + "|prod_no_condvar\\.rs"

# Default: full quality gate
default: fmt clippy build test cov

# 1. Formatting check
fmt:
    cargo fmt --check

# 2. Lint check
clippy:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# 3. Compile check
build:
    cargo check --workspace

# 4. Tests
test:
    cargo nextest run --workspace

# 5. Coverage gate (80% line coverage, excluding untestable binaries)
cov:
    cargo llvm-cov nextest --workspace --fail-under-lines 80 \
        --ignore-filename-regex '{{COV_EXCLUDES}}'

# Coverage report in HTML
cov-html:
    cargo llvm-cov nextest --workspace --html \
        --ignore-filename-regex '{{COV_EXCLUDES}}'
    cargo llvm-cov report --html --open
