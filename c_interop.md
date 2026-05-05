# C Interop Inventory

Every `libc::` call and `CString` use in the workspace, grouped by the reason it is used,
with research into available Rust replacements (rustix 1.1.4, nix 0.29.0, std).

Status legend: **✗ No replacement** | **~ Partial** | **✓ Replace**

---

## 1. `libc::write` in signal handlers ✗ No replacement

**Rule**: Signal handlers may only call async-signal-safe functions.  Rust's `println!`,
`eprintln!`, and the entire `std::io` stack are **not** async-signal-safe.  `rustix::io::write`
is also not marked async-signal-safe.  The only correct option is the raw `libc::write(2)`
syscall.

| File | Usage |
|---|---|
| `signals/src/bin/ouch.rs` | `libc::write(1, …)` from SIGINT handler |
| `signals/src/bin/intquit.rs` | `libc::write(1, …)` × 2 from SIGINT/SIGQUIT handlers |
| `signals/src/bin/t_sigsuspend.rs` | `libc::write(1, …)` from SIGUSR1 handler |
| `signals/src/bin/catch_rtsigs.rs` | `libc::write(1, …)` × 2 from SIGRTMIN/+1 handlers |
| `timers/src/bin/real_timer.rs` | `libc::write(1, …)` from SIGALRM handler |

---

## 2. `libc::_exit` after fork ✗ No replacement

After `fork(2)`, the child must call `_exit(2)` — not `exit(3)` — to avoid flushing
stdio buffers twice and running `Drop`/`atexit` handlers on resources shared with the
parent.  `std::process::exit` calls C `exit()` which runs `atexit` handlers.
`std::process::abort` sends `SIGABRT`.  Neither rustix nor nix wraps `_exit`.

| File | Usage |
|---|---|
| `mmap/src/bin/anon_mmap.rs` | `libc::_exit(0)` in forked child |
| `procexec/src/bin/fork_file_sharing.rs` | `libc::_exit(0)` in forked child |
| `tlpi_common/src/daemon.rs` | `libc::_exit(0)` × 3 in intermediate parent |

---

## 3. `sbrk` / `malloc` / `free` ✗ No replacement

`sbrk(2)` manipulates the program break directly; neither rustix nor nix wrap it.
`malloc`/`free` are demonstrated deliberately — using Rust's allocator API (`std::alloc`)
would hide the C heap mechanics that TLPI §7 is teaching.

| File | Usage |
|---|---|
| `memalloc/src/bin/free_and_sbrk.rs` | `libc::sbrk(0)`, `libc::sbrk(n)`, `libc::malloc`, `libc::free`, `libc::c_void` |

---

## 4. `sysconf(3)` ~ Partial replacement

rustix 1.x does not expose a general `sysconf`.  However two specific values have
first-class rustix wrappers:

| `_SC_*` constant | Rust replacement |
|---|---|
| `_SC_PAGESIZE` | `rustix::param::page_size() -> usize` |
| `_SC_CLK_TCK` | `rustix::param::clock_ticks_per_second() -> u64` |
| `_SC_ARG_MAX`, `_SC_CHILD_MAX`, `_SC_OPEN_MAX`, `_SC_STREAM_MAX`, `_SC_NGROUPS_MAX` | No wrapper — keep `libc::sysconf` |
| `_SC_GETPW_R_SIZE_MAX` (buf size hint) | No wrapper — keep `libc::sysconf` |

**Action**: Replace the two wrapped constants in `t_sysconf.rs`; keep libc for the rest.

| File | Status |
|---|---|
| `syslim/src/bin/t_sysconf.rs` | Partially replaceable (2 of 7 constants) |
| `users_groups/src/bin/t_getpwnam_r.rs` | `_SC_GETPW_R_SIZE_MAX` — keep libc |

---

## 5. `fpathconf(3)` ✓ Replace with nix

nix 0.29.0 provides `nix::unistd::fpathconf(fd, PathconfVar) -> Result<Option<c_long>>`.
`PathconfVar` is an enum covering all `_PC_*` values including `NAME_MAX`, `PATH_MAX`,
`LINK_MAX`, `CHOWN_RESTRICTED`, `NO_TRUNC`.

**Action**: Replace `libc::fpathconf` + `libc::_PC_*` with `nix::unistd::fpathconf` in
`t_fpathconf.rs`.  Also remove the `libc::AT_FDCWD` hack — open the path with rustix and
pass the `BorrowedFd`.

| File | Replacement |
|---|---|
| `syslim/src/bin/t_fpathconf.rs` | `nix::unistd::fpathconf(fd, PathconfVar::NAME_MAX)` etc. |

---

## 6. POSIX time formatting ✗ No replacement

`strftime(3)`, `strptime(3)`, `localtime_r(3)`, `gmtime_r(3)`, `mktime(3)` have no
equivalent in the Rust standard library.  rustix explicitly does not implement them.
The `chrono`/`time` crates exist but using them would misrepresent the POSIX API that
TLPI §10 is teaching.  Keep libc throughout the `time` crate.

| File | Usage |
|---|---|
| `time/src/bin/calendar_time.rs` | `libc::tm`, `libc::time_t`, `localtime_r`, `gmtime_r`, `mktime`, `strftime` |
| `time/src/bin/show_time.rs` | `libc::localtime_r`, `libc::strftime` |
| `time/src/bin/strtime.rs` | `libc::strptime`, `libc::mktime` |
| `tlpi_common/src/time.rs` | `libc::localtime_r` — shared helper |

---

## 7. `times(2)` ✗ No replacement

Neither rustix nor nix wraps `times(2)` or exposes the `tms` struct.

| File | Usage |
|---|---|
| `time/src/bin/process_time.rs` | `libc::times`, `libc::tms` |

---

## 8. `nanosleep(2)` ~ Partial replacement

nix does not wrap plain `nanosleep`.  The remainder-on-`EINTR` loop pattern requires
access to the remaining-time output pointer, which only the raw libc call provides.
Keep `libc::nanosleep` for `t_nanosleep.rs`.

For `clock_nanosleep`, nix 0.29.0 provides a full wrapper — see §9 below.

| File | Status |
|---|---|
| `timers/src/bin/t_nanosleep.rs` | Keep `libc::nanosleep` + `libc::EINTR` |

---

## 9. `clock_nanosleep(2)` with `TIMER_ABSTIME` ✓ Replace with nix

nix 0.29.0: `nix::time::clock_nanosleep(ClockId, ClockNanosleepFlags, &TimeSpec) -> Result<TimeSpec>`
where `ClockNanosleepFlags::TIMER_ABSTIME` is available and the return value carries the
remaining time (for the non-absolute case).

**Action**: Replace `libc::clock_nanosleep` + `libc::TIMER_ABSTIME` + `libc::timespec`
with the nix wrapper in `t_clock_nanosleep.rs`.

| File | Replacement |
|---|---|
| `timers/src/bin/t_clock_nanosleep.rs` | `nix::time::clock_nanosleep(ClockId::Realtime, ClockNanosleepFlags::TIMER_ABSTIME, &ts)` |

---

## 10. `setitimer(2)` ~ Partial replacement

nix's `Timer` API wraps POSIX `timer_create`/`timer_settime` (not `setitimer`), which is
a different — though related — mechanism.  There is no nix wrapper for `setitimer(2)` with
`ITIMER_REAL` / `itimerval` / `timeval` struct fields.  Keep libc.

`libc::pause()` (wait for any signal) similarly has no rustix/nix wrapper.

| File | Usage |
|---|---|
| `timers/src/bin/real_timer.rs` | `libc::setitimer`, `libc::itimerval`, `libc::timeval`, `libc::ITIMER_REAL`, `libc::pause` |

---

## 11. `mlockall(2)` / `munlockall(2)` ✓ Replace with rustix

rustix 1.1.4 provides:
- `rustix::mm::mlockall(MlockAllFlags) -> io::Result<()>`
- `rustix::mm::munlockall() -> io::Result<()>`
- `MlockAllFlags::CURRENT` (= `MCL_CURRENT`), `MlockAllFlags::FUTURE`

**Action**: Replace `libc::mlockall`/`libc::munlockall`/`libc::MCL_CURRENT` in `memlock.rs`.

| File | Replacement |
|---|---|
| `vmem/src/bin/memlock.rs` | `rustix::mm::mlockall(MlockAllFlags::CURRENT)`, `rustix::mm::munlockall()` |

---

## 12. Password/group database ~ Partial replacement

nix 0.29.0 provides `nix::unistd::User` and `nix::unistd::Group` backed by `getpwnam_r`
and `getgrnam_r` (reentrant, thread-safe):

| libc usage | nix replacement |
|---|---|
| `libc::getpwnam` (lookup by name) | `nix::unistd::User::from_name(&str) -> Result<Option<User>>` |
| `libc::getpwnam_r` (reentrant) | same — `User::from_name` calls `getpwnam_r` internally |
| `libc::getgrnam` (group by name) | `nix::unistd::Group::from_name(&str) -> Result<Option<Group>>` |
| `libc::getpwent` / `setpwent` / `endpwent` (iteration) | **No nix wrapper** — keep libc |

**Action**:
- `ugid_functions.rs`: replace `libc::getpwnam` → `User::from_name`, `libc::getgrnam` → `Group::from_name`
- `t_getpwnam_r.rs`: replace manual `libc::getpwnam_r` → `User::from_name`
- `t_getpwent.rs`: keep libc (no nix wrapper for iteration)

---

## 13. `sigsuspend(2)` ✓ Replace with nix; `sigwaitinfo(2)` ✗ Keep libc

nix 0.29.0: `nix::sys::signal::SigSet` has a `.suspend() -> Result<()>` method that calls
`sigsuspend(2)` with the set used as the temporary mask.  Signal set construction
(`SigSet::empty()`, `.add(Signal)`, `.thread_block()`) is fully wrapped.

`sigwaitinfo(2)` has **no nix wrapper**.  The `siginfo_t` output struct is only in libc.

**Action**: Replace raw `libc::sigset_t` manipulation in `t_sigsuspend.rs` with
`nix::sys::signal::SigSet`.  Keep libc in `t_sigwaitinfo.rs`.

| File | Action |
|---|---|
| `signals/src/bin/t_sigsuspend.rs` | Replace with `SigSet::empty()`, `set.add(Signal::SIGUSR1)`, `set.thread_block()`, `mask.suspend()` |
| `signals/src/bin/t_sigwaitinfo.rs` | Keep libc — no nix `sigwaitinfo` |

---

## 14. `signalfd(2)` ~ Partial replacement

nix 0.29.0 provides `nix::sys::signalfd::SignalFd` and re-exports `libc::signalfd_siginfo`
as `nix::sys::signalfd::siginfo`.  `SignalFd::read_signal() -> Result<Option<siginfo>>`
reads one event without a raw `libc::read` call.

**Action**: Replace the raw `libc::signalfd` + `libc::read` + `libc::close` in
`signalfd_sigval.rs` with `nix::sys::signalfd::SignalFd`.  Signal masking (`sigprocmask`)
can stay as nix `SigSet::thread_block()`.  The `siginfo` struct itself still comes from
the nix re-export of libc.

| File | Replacement |
|---|---|
| `signals/src/bin/signalfd_sigval.rs` | `SignalFd::with_flags(&mask, SfdFlags::SFD_CLOEXEC)`, `sfd.read_signal()` |

---

## 15. `SYS_close_range` ✗ No replacement

`close_range(2)` (Linux 5.9+) is not wrapped by rustix or nix in the versions currently
in the workspace.  Keep `libc::syscall(libc::SYS_close_range, …)`.

| File | Usage |
|---|---|
| `fileio/src/bin/close_range.rs` | `libc::syscall`, `libc::SYS_close_range` |

---

## 16. POSIX byte-range lock struct (`flock`) ✗ No replacement

`fcntl(F_SETLK/F_GETLK)` for byte-range locking requires populating a `libc::flock` struct
with `l_type`, `l_whence`, `l_start`, `l_len` fields.  nix's `Flock<T>` RAII type wraps
BSD-style whole-file `flock(2)`, not POSIX byte-range `fcntl` locks — a different
syscall entirely.  `FcntlArg::F_SETLK` in nix still accepts `*mut libc::flock`.

| File | Usage |
|---|---|
| `filelock/src/bin/i_fcntl_locking.rs` | `libc::flock`, `libc::F_RDLCK/F_WRLCK/F_UNLCK/SEEK_SET` |
| `filelock/src/bin/region_locking.rs` | same |
| `filelock/src/bin/create_pid_file.rs` | `libc::flock`, `libc::F_WRLCK/SEEK_SET` |

---

## 17. `errno` constants ✓ Replace with `rustix::io::Errno`

`rustix::io::Errno` provides the full Linux errno table as associated constants
(`Errno::PERM`, `Errno::NOENT`, `Errno::NOMEM`, …) including obscure entries like
`EHWPOISON`.  This is a superset of `std::io::ErrorKind` and avoids the libc dependency
for the error-name table in `tlpi_common`.

**Action**: Replace `libc::EPERM` etc. with `rustix::io::Errno::PERM.raw_os_error()` (or
compare `rustix::io::Errno` values directly) in `tlpi_common/src/ename.rs`.

| File | Replacement |
|---|---|
| `tlpi_common/src/ename.rs` | `rustix::io::Errno::PERM`, `::NOENT`, … |

---

## 18. `CString` for C string arguments ~ Always required, but reducible

`CString` (or `&CStr`) is unavoidable when calling any C function that takes
`*const c_char`.  However some call sites can switch to nix wrappers that accept
`&[&CStr]` or `&str` directly:

| File | Count | Current use | Can reduce? |
|---|---|---|---|
| `procexec/src/bin/t_execve.rs` | 5 | Raw `libc::execve` with pointer arrays | ✓ Use `nix::unistd::execve(&CStr, &[&CStr], &[&CStr])` — CStr still needed but no raw pointers |
| `procexec/src/bin/closeonexec.rs` | 3 | Raw `libc::execve` | ✓ Same as above |
| `time/src/bin/calendar_time.rs` | 1 | `strftime` format string | ✗ No alternative |
| `time/src/bin/show_time.rs` | 1 | `strftime` format string | ✗ No alternative |
| `time/src/bin/strtime.rs` | 3 | `strptime` input + format | ✗ No alternative |
| `users_groups/src/bin/ugid_functions.rs` | 2 | `getpwnam`/`getgrnam` | ✓ `User::from_name(&str)` takes `&str` — no CString needed |
| `users_groups/src/bin/t_getpwnam_r.rs` | 1 | `getpwnam_r` username | ✓ `User::from_name(&str)` — no CString needed |

---

## 19. `getppid()` ✓ Replace with nix

`nix::unistd::getppid() -> Pid` wraps `getppid(2)` and returns a typed `Pid` directly
(not `Option<Pid>` — it never returns None for non-init processes).
`rustix::process::getppid() -> Option<Pid>` also works but requires handling `None`.

**Action**: Replace `libc::getppid()` in `t_fork.rs` with `nix::unistd::getppid()`.

| File | Replacement |
|---|---|
| `procexec/src/bin/t_fork.rs` | `nix::unistd::getppid()` |

---

## 20. `libc::pause()` / `alarm()` ✓ Done

`nix::unistd::pause()` wraps `pause(2)`.  `nix::unistd::alarm::set(seconds: u32) ->
Option<u32>` wraps `alarm(2)` (returns any previous alarm).  All call sites updated.

| File | Usage |
|---|---|
| `pgsjc/src/bin/catch_SIGHUP.rs` | `libc::alarm(60)`, `libc::pause()` |
| `pgsjc/src/bin/disc_SIGHUP.rs` | `libc::alarm(60)`, `libc::pause()` |
| `pgsjc/src/bin/handling_SIGTSTP.rs` | `libc::pause()` |
| `pgsjc/src/bin/job_mon.rs` | `libc::pause()` |
| `pgsjc/src/bin/orphaned_pgrp_SIGHUP.rs` | `libc::alarm(60)`, `libc::pause()` |
| `signals/src/bin/sig_receiver.rs` | `libc::pause()` |
| `timers/src/bin/real_timer.rs` | `libc::pause()` |

---

## 21. `libc::getpid()` / `libc::getpgrp()` / `libc::raise()` ✓ Done

`nix::unistd::getpid()`, `nix::unistd::getpgrp()`, `nix::sys::signal::raise(Signal)`.
All call sites in `pgsjc` signal handlers updated.  The handlers are pedagogical (they
also use non-async-signal-safe `println!`), so nix typed wrappers are safe in context.

| File | Usage |
|---|---|
| `pgsjc/src/bin/disc_SIGHUP.rs` | `libc::getpid()` in signal handler |
| `pgsjc/src/bin/job_mon.rs` | `libc::getpid()`, `libc::getpgrp()`, `libc::raise(libc::SIGSTOP)` |
| `pgsjc/src/bin/orphaned_pgrp_SIGHUP.rs` | `libc::getpid()` in signal handler |
| `procpri/src/bin/demo_sched_fifo.rs` | `libc::getpid()` |

---

## 22. `libc::signal()` for `SIG_DFL` / `SIG_IGN` ✓ Done

Replaced with `nix::sys::signal::sigaction(sig, &SigAction::new(SigHandler::SigDfl, …))`.
`SigHandler::SigDfl` / `SigHandler::SigIgn` are the typed nix equivalents of `SIG_DFL`/`SIG_IGN`.

| File | Usage |
|---|---|
| `pgsjc/src/bin/handling_SIGTSTP.rs` | `libc::signal(libc::SIGTSTP, libc::SIG_DFL)` |

---

## 23. `libc::sigaction` query-only (null `newact`) ✗ No replacement

`libc::sigaction(sig, null(), &mut old_sa)` with a null `newact` pointer is a pure
*query* — it reads the current disposition without modifying it.  nix's `sigaction()`
always installs a new action; there is no query-only variant.  Keep raw libc for
`handling_SIGTSTP.rs`'s "is SIGTSTP already ignored?" check.

| File | Usage |
|---|---|
| `pgsjc/src/bin/handling_SIGTSTP.rs` | `libc::sigaction(sig, null(), &raw mut old_sa)` |

---

## 24. `libc::__errno_location()` ✗ No replacement

Signal handlers that call non-async-signal-safe functions (like `println!`) must
save/restore `errno` across the handler to avoid corrupting the interrupted code path.
Neither rustix nor nix exposes direct `errno` read/write; the only option is the
platform-specific `libc::__errno_location()` (Linux x86-64).

| File | Usage |
|---|---|
| `pgsjc/src/bin/handling_SIGTSTP.rs` | Save/restore errno in SIGTSTP handler |

---

## 25. `O_ASYNC` / `F_SETOWN` fcntl ✗ No replacement

Signal-driven I/O requires enabling `O_ASYNC` on a file descriptor and setting its
owner via `F_SETOWN`.  Neither rustix nor nix exposes these fcntl commands or the
`O_ASYNC` flag.  Keep `libc::fcntl`.

| File | Usage |
|---|---|
| `altio/src/bin/demo_sigio.rs` | `libc::fcntl(fd, F_SETOWN, pid)`, `libc::fcntl(fd, F_SETFL, flags \| O_ASYNC)` |

---

## 26. SysV IPC — full suite ✗ No wrapper in any maintained crate

**Research result (2026-05):** nix 0.29–0.31 has **no** `msg`, `sem`, or `shm` features.
Confirmed by inspecting `Cargo.toml` feature lists and source of all three released versions.

Other candidates evaluated:
| Crate | Verdict |
|---|---|
| `ipc-rs` 0.4.2 | Abandoned 2019; message queues only; requires nightly Rust |
| `sysvmq` 0.1.1 | Message queues only; GPL-3.0 licence conflict; sparse maintenance |
| `rust-sysv-ipc` | 4 commits, no releases, unmaintained |

**Conclusion**: `libc` is the only correct option for all SysV IPC syscalls.  `CString` is
required wherever a path string must be passed to `ftok(3)`.  `semctl(2)` is variadic in C
(`...`); libc declares it that way and Rust can call variadic C functions directly.

Constants not in `libc` (must use raw integer literals):
| Constant | Value | Notes |
|---|---|---|
| `GETVAL` | 12 | semctl — get single semaphore value |
| `GETALL` | 13 | semctl — get all values into array |
| `GETNCNT` | 14 | semctl — count of processes waiting for increment |
| `GETZCNT` | 15 | semctl — count of processes waiting for zero |
| `GETPID` | 11 | semctl — PID of last semop |
| `SETVAL` | 16 | semctl — set single semaphore value |
| `SETALL` | 17 | semctl — set all values from array |
| `SEM_INFO` | 19 | semctl — Linux-specific system-wide semaphore info |
| `SHM_INFO` | 14 | shmctl — Linux-specific system-wide shm info |
| `MSG_INFO` | 12 | msgctl — Linux-specific system-wide msg queue info |
| `MSG_STAT` | 11 | msgctl — get stats by index (not by msqid) |

| File | Usage |
|---|---|
| `altio/src/bin/select_mq.rs` | `libc::msgrcv`, `libc::c_long` (message type field) |
| `svipc/src/bin/t_ftok.rs` | `libc::ftok`, `libc::stat`, `CString` |
| `svipc/src/bin/svmsg_demo_server.rs` | `libc::ftok`, `libc::msgget`, `libc::msgctl` |
| `svmsg/src/bin/svmsg_create.rs` | `libc::msgget` |
| `svmsg/src/bin/svmsg_send.rs` | `libc::msgsnd` |
| `svmsg/src/bin/svmsg_receive.rs` | `libc::msgrcv` |
| `svmsg/src/bin/svmsg_rm.rs` | `libc::msgctl(IPC_RMID)` |
| `svmsg/src/bin/svmsg_chqbytes.rs` | `libc::msgctl(IPC_SET)` with `msqid_ds` |
| `svmsg/src/bin/svmsg_info.rs` | `libc::msgctl(IPC_STAT)` |
| `svmsg/src/bin/svmsg_file_server.rs` | `libc::msgget`, `libc::msgrcv`, `libc::msgsnd`, fork |
| `svmsg/src/bin/svmsg_file_client.rs` | `libc::msgget`, `libc::msgsnd`, `libc::msgrcv` |
| `svsem/src/bin/svsem_create.rs` | `libc::semget` |
| `svsem/src/bin/svsem_op.rs` | `libc::semop`, `libc::sembuf` |
| `svsem/src/bin/svsem_setall.rs` | `libc::semctl(SETALL)` |
| `svsem/src/bin/svsem_mon.rs` | `libc::semctl(IPC_STAT)`, `libc::semid_ds` |
| `svsem/src/bin/svsem_info.rs` | `libc::semctl(SEM_INFO=19)` |
| `svsem/src/bin/svsem_rm.rs` | `libc::semctl(IPC_RMID)` |
| `svsem/src/bin/svsem_demo.rs` | `libc::semget`, `libc::semop` |
| `svsem/src/bin/svsem_good_init.rs` | `libc::semget`, `libc::semctl(IPC_STAT)` |
| `svsem/src/bin/svsem_bad_init.rs` | `libc::semget` |
| `svshm/src/bin/svshm_create.rs` | `libc::shmget` |
| `svshm/src/bin/svshm_attach.rs` | `libc::shmat`, `libc::shmdt` |
| `svshm/src/bin/svshm_mon.rs` | `libc::shmctl(IPC_STAT)`, `libc::shmid_ds` |
| `svshm/src/bin/svshm_info.rs` | `libc::shmctl(SHM_INFO=14)` |
| `svshm/src/bin/svshm_lock.rs` | `libc::shmctl(SHM_LOCK)` |
| `svshm/src/bin/svshm_unlock.rs` | `libc::shmctl(SHM_UNLOCK)` |
| `svshm/src/bin/svshm_rm.rs` | `libc::shmctl(IPC_RMID)` |
| `svshm/src/bin/svshm_xfr_writer.rs` | `libc::shmget`, `libc::shmat`, `libc::semget`, `libc::semop` |
| `svshm/src/bin/svshm_xfr_reader.rs` | `libc::shmget`, `libc::shmat`, `libc::semop`, `libc::shmdt` |

---

## 27. `libc::iovec` for io_uring registered buffers ✗ Required by io-uring crate

The `io-uring` crate's `Submitter::register_buffers(&[libc::iovec])` explicitly requires
`libc::iovec` in its public API (as of io-uring 0.7.x).  `std::io::IoSliceMut` cannot
be passed here.  This is a hard constraint from the external library, not a design choice.

| File | Usage |
|---|---|
| `io_uring/src/bin/fixed_buffers.rs` | `libc::iovec` passed to `register_buffers` |
| `pidfd/src/bin/process_madvise.rs` | `libc::iovec` passed to `SYS_process_madvise` syscall |

---

## 28. `libc::close` in fork-before-exec context ✗ Keep

After `fork(2)` and before `exec(2)`, the child must close file descriptors that should
not be inherited.  These descriptors are held as raw `i32` values (pipe ends returned by
nix's `pipe2`), not as `OwnedFd`.  Wrapping them in `OwnedFd` and dropping would be
correct too, but the raw `libc::close(fd)` pattern better mirrors the C example and
avoids subtle double-close hazards if the fd was already transferred to an `OwnedFd` in
the parent's scope.

| File | Usage |
|---|---|
| `pipes/src/bin/simple_pipe.rs` | `libc::close(rfd)`, `libc::close(wfd)` in child before exec |
| `pipes/src/bin/change_case.rs` | `libc::close(…)` × 6 in child and parent post-fork |
| `io_uring/src/bin/multishot_accept.rs` | `libc::close(conn_fd)` on raw fd from accept |

---

## 29. `libc::getaddrinfo` / `freeaddrinfo` ✗ No nix wrapper

nix 0.29.0 does not provide a wrapper for the POSIX `getaddrinfo(3)` / `freeaddrinfo(3)`
address resolution API.  The sockets library helper (`sockets/src/lib.rs`) uses raw libc
throughout for address resolution.  Keep libc.

| File | Usage |
|---|---|
| `sockets/src/lib.rs` | `libc::getaddrinfo`, `libc::freeaddrinfo`, `libc::addrinfo`, `libc::gai_strerror` |
| `sockets/src/bin/list_host_addresses.rs` | same |
| `sockets/src/bin/t_gethostbyname.rs` | same |
| `sockets/src/bin/t_getservbyname.rs` | `libc::getservbyname` |

---

## 30. `SOCK_STREAM` / `SOCK_DGRAM` / `AF_INET` in socket type arguments ✗ No replacement

The `sockets/src/lib.rs` helper passes raw socket type constants (`libc::SOCK_STREAM`,
`SOCK_DGRAM`, `AF_INET`, `AF_INET6`, `AF_UNSPEC`) to `libc::socket()` and
`libc::connect()` directly, since the inet_connect/inet_listen helpers predate nix socket
types.  nix provides typed `AddressFamily` and `SockType` enums but reworking the helper
to use `nix::sys::socket::socket()` would be a full API redesign.

| File | Usage |
|---|---|
| `sockets/src/lib.rs` | `libc::socket`, `libc::connect`, `libc::bind`, `libc::listen`, `libc::SOCK_CLOEXEC` |
| `sockets/src/bin/id_echo_cl.rs` | `libc::SOCK_DGRAM` argument |
| `sockets/src/bin/is_echo_cl.rs` | `libc::SOCK_STREAM` argument |
| `sockets/src/bin/is_seqnum_cl.rs` | `libc::SOCK_STREAM` argument |
| `sockets/src/bin/is_seqnum_v2_cl.rs` | `libc::SOCK_STREAM` argument |

---

## 31. `libc::syslog` / `openlog` / `closelog` ✗ No nix wrapper

The syslog API is not wrapped by rustix or nix 0.29.0.  Keep libc.  The ident string
passed to `openlog` must live for the duration of `openlog`/`closelog` — a lifetime
invariant that is documented with a `SAFETY` comment.

| File | Usage |
|---|---|
| `daemons/src/bin/t_syslog.rs` | `libc::openlog`, `libc::syslog`, `libc::closelog`, `libc::LOG_*` |

---

## 32. `libc::sched_setscheduler` / `sched_getscheduler` / `sched_param` ✗ No nix wrapper

nix 0.29.0 wraps `sched_setaffinity`, `sched_getaffinity`, and `sched_yield` (the CPU
affinity and yield APIs) but does **not** wrap `sched_setscheduler(2)` /
`sched_getscheduler(2)` which control the scheduling *policy* (FIFO, RR, BATCH, IDLE,
OTHER) and priority.  The `sched_param` struct and `SCHED_*` constants must come from libc.

| File | Usage |
|---|---|
| `procpri/src/bin/demo_sched_fifo.rs` | `libc::sched_setscheduler`, `libc::sched_param`, `libc::SCHED_FIFO`, `libc::sched_get_priority_min` |
| `procpri/src/bin/sched_set.rs` | same set |
| `procpri/src/bin/sched_view.rs` | `libc::sched_getscheduler`, `libc::sched_getparam`, `libc::sched_param` |

---

## 33. `libc::clone_args` + `SYS_clone3` ✗ No wrapper

`clone3(2)` (Linux 5.3+) with `CLONE_PIDFD` is not wrapped by rustix, nix, or any stable
Rust crate.  The `libc::clone_args` struct and `libc::SYS_clone3` constant are the only
path.  `libc::waitpid` is used alongside since nix's `waitpid` wraps the same syscall and
is interchangeable, but the raw pid from `clone3` is an `i64` that needs casting.

| File | Usage |
|---|---|
| `pidfd/src/bin/clone3_pidfd.rs` | `libc::clone_args`, `libc::CLONE_PIDFD`, `libc::SYS_clone3`, `libc::waitpid` |

---

## 34. `SYS_process_madvise` ✗ No wrapper

`process_madvise(2)` (Linux 5.10+) accepts a pidfd and advises the kernel on the memory
usage of another process.  Not in rustix or nix.  `libc::iovec` is required as the range
descriptor array.  `libc::MADV_COLD` is the advice constant.

| File | Usage |
|---|---|
| `pidfd/src/bin/process_madvise.rs` | `libc::syscall(SYS_process_madvise, …)`, `libc::iovec`, `libc::MADV_COLD` |

---

## 35. `libc::c_int` in `extern "C" fn` signal handler signatures ✗ Required ABI

Signal handlers registered via `sigaction` / nix `SigHandler::Handler` must have the
C-ABI signature `extern "C" fn(libc::c_int)`.  The `libc::c_int` type alias is required
to express this signature correctly.  This is true even when the handler body uses only
nix/rustix APIs.

| File | Usage |
|---|---|
| All files with signal handlers | `extern "C" fn handler(_sig: libc::c_int)` |

---

## 36. `libc::kill` ~ Partial replacement

`nix::sys::signal::kill(Pid, Signal)` wraps `kill(2)`.  The pattern
`libc::kill(libc::getpid(), sig)` is equivalent to `raise(sig)`, already available as
`nix::sys::signal::raise(Signal)`.

However, real-time signals (`SIGRTMIN + n`) are a dynamic range not representable in nix's
compile-time `Signal` enum.  Files sending RT signals must keep libc.

**Action**: Replace `libc::kill(libc::getpid(), libc::SIGINT/SIGQUIT/SIGUSR1)` with
`nix::sys::signal::raise(Signal::SIGINT/…)` in `intquit.rs`, `ouch.rs`, `t_sigwaitinfo.rs`.
Keep libc in `catch_rtsigs.rs`.

| File | Action |
|---|---|
| `signals/src/bin/intquit.rs` | ✓ `raise(Signal::SIGINT)`, `raise(Signal::SIGQUIT)` |
| `signals/src/bin/ouch.rs` | ✓ `raise(Signal::SIGINT)` × 2 |
| `signals/src/bin/t_sigwaitinfo.rs` | ✓ `raise(Signal::SIGUSR1)` |
| `signals/src/bin/catch_rtsigs.rs` | ✗ Keep — `SIGRTMIN()` is a runtime value, not in nix `Signal` |

---

## 37. `libc::waitpid` ~ Partial replacement

`nix::sys::wait::waitpid(Option<Pid>, WaitPidFlag)` wraps `waitpid(2)`.
- `waitpid(-1, ...)` → `waitpid(None, flag)`
- `waitpid(pid, ...)` → `waitpid(Some(Pid::from_raw(pid)), flag)`

SysV IPC files use libc throughout; keeping libc for `waitpid` there is consistent.

**Action**: Replace in `procexec/clone3.rs` and `multi_SIGCHLD.rs`.  Keep libc in
`clone3_pidfd.rs` (raw `i64` pid from `SYS_clone3` needs `as i32` cast) and svsem files.

| File | Action |
|---|---|
| `procexec/src/bin/clone3.rs` | ✓ `waitpid(Some(Pid::from_raw(child_pid)), WaitPidFlag::empty())` |
| `procexec/src/bin/multi_SIGCHLD.rs` | ✓ `waitpid(None, WaitPidFlag::WNOHANG)` |
| `pidfd/src/bin/clone3_pidfd.rs` | ~ Keep — raw `i64` pid from raw `SYS_clone3` syscall |
| `svsem/src/bin/binary_sems.rs` | ~ Keep — consistent with surrounding SysV IPC libc usage |
| `svsem/src/bin/event_flags.rs` | ~ Keep — same |
| `svsem/src/bin/svsem_demo.rs` | ~ Keep — same |

---

## 38. `libc::getpid()` remaining call sites ~ Partial replacement

§21 covered `pgsjc/` signal handlers; other packages still use `libc::getpid()`.
`nix::unistd::getpid() -> Pid` is the typed replacement; `.as_raw()` gives the `i32`.
In signal handlers `libc::getpid()` is async-signal-safe and acceptable; use nix outside
handlers for consistency.

| File | Context | Action |
|---|---|---|
| `inotify/src/bin/dnotify.rs` | Raw `pid_t` passed to `F_SETOWN` fcntl | ~ Keep — fcntl takes raw int; cast from `Pid` is noise |
| `procpri/src/bin/demo_sched_fifo.rs` | Printed in CPU loop | ✓ `nix::unistd::getpid().as_raw()` |
| `loginacct/src/bin/utmpx_login.rs` | Assigned to `ut_pid: pid_t` field | ~ Keep — `libc::pid_t` field; direct assignment cleaner |
| `procexec/src/bin/t_clone.rs` | Reads namespace-visible PID in child | ~ Keep — comment documents intentional libc use for ns PID |
| `seccomp/src/bin/seccomp_trap_sigsys.rs` | Passed to BPF filter construction | ✓ `nix::unistd::getpid().as_raw()` |
| `seccomp/src/bin/seccomp_multiarch.rs` | Same | ✓ same |
| `signals/src/bin/catch_rtsigs.rs` | Inside signal handler + kill arg | ~ Part of §36 pattern; keep as libc (RT signals) |
| `svsem/src/bin/svsem_demo.rs` | Printed while holding semaphore | ~ Keep — consistent with SysV IPC libc usage |

---

## 39. `libc::getppid()` / `libc::getuid()` remaining call sites ✓ Replace with nix

Two isolated call sites not covered by §19 / §21.

| File | Call | Replacement |
|---|---|---|
| `seccomp/src/bin/seccomp_perf.rs` | `libc::getppid()` | `nix::unistd::getppid().as_raw()` |
| `seccomp/src/bin/seccomp_logging.rs` | `libc::getuid()` | `nix::unistd::getuid().as_raw()` |

---

## 40. `libc::SIGRTMIN()` real-time signal numbers ✗ No replacement

Real-time signals (`SIGRTMIN`–`SIGRTMAX`) have a dynamic range on Linux (the base number
depends on `__libc_current_sigrtmin` at runtime).  nix's `Signal` enum is a compile-time
enum and cannot represent RT signal numbers.  `libc::SIGRTMIN()` is a C function returning
the current base; no Rust equivalent exists.

| File | Usage |
|---|---|
| `signals/src/bin/catch_rtsigs.rs` | `libc::SIGRTMIN()`, `libc::SIGRTMIN() + 1` |

---

## 41. `libc::prctl` zero-signal reset ✗ Keep (one call site)

`nix::sys::prctl::set_pdeathsig(Signal)` covers `PR_SET_PDEATHSIG` for real signals.
Passing `0` (which *clears* the pdeathsig setting) is not representable as a `Signal`.
The one remaining raw `libc::prctl` call is in test cleanup and cannot use the nix wrapper.

| File | Usage |
|---|---|
| `procexec/src/bin/pdeath_signal.rs` (test) | `libc::prctl(libc::PR_SET_PDEATHSIG, 0i32, …)` to clear |

---

## 42. `libc::statvfs64` / `statvfs` ✗ No replacement

rustix exposes `statfs(2)` via `rustix::fs::statfs` (Linux-specific, `f_type`, `f_bsize`).
It does **not** expose the POSIX `statvfs(3)` API (`f_frsize`, `f_flag` as `ST_RDONLY`
etc.).  nix 0.29 also has no `statvfs` wrapper.

| File | Usage |
|---|---|
| `filesys/src/bin/t_statvfs.rs` | `libc::statvfs64`, `libc::ST_RDONLY`, `libc::ST_NOSUID`, `libc::ST_NODEV`, `libc::ST_NOEXEC` |

---

## 43. Unnamed POSIX semaphores (`sem_init` / `sem_wait` / `sem_post` / `sem_destroy`) ✗ No replacement

nix 0.29 wraps named semaphores (via a `semaphore` feature that was removed) but has no
wrapper for **unnamed** POSIX semaphores (`sem_init(3)` / `sem_destroy(3)`).  The heap-
allocated `Box<libc::sem_t>` pattern in `thread_incr_psem_unnamed.rs` is required.

| File | Usage |
|---|---|
| `threads/src/bin/thread_incr_psem_unnamed.rs` | `libc::sem_t`, `libc::sem_init`, `libc::sem_wait`, `libc::sem_post`, `libc::sem_destroy` |

---

## 44. Named POSIX semaphores (`sem_open` / `sem_post` / `sem_wait` / `sem_timedwait` / `sem_getvalue` / `sem_close` / `sem_unlink`) ✗ No replacement

nix 0.29–0.31 has no named semaphore wrappers.  The entire `psem/` crate uses libc.
Platform note: `SEM_FAILED` on Linux/glibc is `NULL` (`(sem_t*)0`), not `(sem_t*)-1`
(libc crate does not define `SEM_FAILED` for Linux); compare result with `.is_null()`.

| File | Usage |
|---|---|
| `psem/src/bin/psem_create.rs` | `libc::sem_open`, `libc::O_CREAT`, `libc::O_EXCL` |
| `psem/src/bin/psem_post.rs` | `libc::sem_post`, `libc::sem_close` |
| `psem/src/bin/psem_wait.rs` | `libc::sem_wait`, `libc::sem_close` |
| `psem/src/bin/psem_trywait.rs` | `libc::sem_trywait`, `libc::sem_close` |
| `psem/src/bin/psem_timedwait.rs` | `libc::sem_timedwait`, `libc::timespec` |
| `psem/src/bin/psem_getvalue.rs` | `libc::sem_getvalue` |
| `psem/src/bin/psem_unlink.rs` | `libc::sem_unlink` |
| `psem/src/bin/thread_incr_psem.rs` | `libc::sem_open`, `libc::sem_wait`, `libc::sem_post`, `libc::sem_close`, `libc::sem_unlink` |

---

## 45. POSIX message queues ~ Partial replacement

nix 0.29 provides the `mqueue` feature: `mq_open`, `mq_close`, `mq_send`, `mq_receive`,
`mq_getattr`, `mq_setattr`, `mq_unlink`.  However, `mq_notify(3)` with `SIGEV_THREAD` or
`SIGEV_SIGNAL` is **absent from nix 0.29** — use `libc::mq_notify` with a manually
constructed `libc::sigevent`.  nix's `SigevNotify` has no `SigevThread` variant; use a
custom `#[repr(C)] struct SigeventThread` matching the x86_64 glibc layout.

| File | Status |
|---|---|
| `pmsg/src/bin/pmsg_create.rs` | ✓ `nix::mqueue::mq_open` |
| `pmsg/src/bin/pmsg_send.rs` | ✓ `nix::mqueue::mq_send` |
| `pmsg/src/bin/pmsg_receive.rs` | ✓ `nix::mqueue::mq_receive` |
| `pmsg/src/bin/pmsg_getattr.rs` | ✓ `nix::mqueue::mq_getattr` |
| `pmsg/src/bin/pmsg_unlink.rs` | ✓ `nix::mqueue::mq_unlink` |
| `pmsg/src/bin/mq_notify_sig.rs` etc. (6 files) | ✗ `libc::mq_notify` — not in nix 0.29 |

---

## Completed replacements (§5–§19)

The following items from the original action plan have been implemented:

| # | Item | Done in |
|---|---|---|
| 4 | `_SC_PAGESIZE`/`_SC_CLK_TCK` → `rustix::param` | `syslim/src/bin/t_sysconf.rs` |
| 5 | `fpathconf` → `nix::unistd::fpathconf` | `syslim/src/bin/t_fpathconf.rs` |
| 9 | `clock_nanosleep` → `nix::time::clock_nanosleep` | `timers/src/bin/t_clock_nanosleep.rs` |
| 11 | `mlockall`/`munlockall` → `rustix::mm` | `vmem/src/bin/memlock.rs` |
| 12 | `getpwnam`/`getgrnam` → `nix::unistd::User/Group::from_name` | `users_groups/src/bin/ugid_functions.rs`, `t_getpwnam_r.rs` |
| 13 | `sigsuspend` → `SigSet::suspend()` | `signals/src/bin/t_sigsuspend.rs` |
| 14 | `signalfd` → `nix::sys::signalfd::SignalFd` | `signals/src/bin/signalfd_sigval.rs` |
| 17 | `errno` constants → `nix::errno::Errno` | `tlpi_common/src/ename.rs` |
| 18 | raw `execve` → `nix::unistd::execve` (CString still required) | `procexec/src/bin/t_execve.rs`, `closeonexec.rs` |
| 19 | `getppid` → `nix::unistd::getppid()` | `procexec/src/bin/t_fork.rs` |

---

## Summary

| # | Category | Status | Action |
|---|---|---|---|
| 1 | `libc::write` in signal handlers | ✗ Keep | Async-signal-safety; no alternative |
| 2 | `libc::_exit` after fork | ✗ Keep | Must skip Drop/atexit; no alternative |
| 3 | `sbrk` / `malloc` / `free` | ✗ Keep | No wrapper; pedagogically required |
| 4 | `sysconf` `_SC_PAGESIZE`/`_SC_CLK_TCK` | ✓ Done | `rustix::param::page_size()` / `clock_ticks_per_second()` |
| 4 | `sysconf` other constants | ✗ Keep | No rustix/nix wrapper |
| 5 | `fpathconf` | ✓ Done | `nix::unistd::fpathconf(fd, PathconfVar)` |
| 6 | `strftime`/`strptime`/`localtime_r` | ✗ Keep | No Rust stdlib equivalent |
| 7 | `times(2)` | ✗ Keep | No rustix/nix wrapper |
| 8 | `nanosleep` | ✗ Keep | Remainder-on-EINTR needs raw pointer |
| 9 | `clock_nanosleep` | ✓ Done | `nix::time::clock_nanosleep(…)` |
| 10 | `setitimer` / `itimerval` | ✗ Keep | No nix wrapper for setitimer |
| 11 | `mlockall` / `munlockall` | ✓ Done | `rustix::mm::mlockall/munlockall` |
| 12 | passwd DB (lookup) | ✓ Done | `nix::unistd::User/Group::from_name` |
| 12 | passwd DB (iteration) | ✗ Keep | No nix wrapper for `getpwent` |
| 13 | `sigsuspend` | ✓ Done | `nix::sys::signal::SigSet::suspend()` |
| 13 | `sigwaitinfo` | ✗ Keep | No nix wrapper |
| 14 | `signalfd` | ✓ Done | `nix::sys::signalfd::SignalFd` |
| 15 | `SYS_close_range` | ✗ Keep | No rustix/nix wrapper |
| 16 | `flock` struct (byte-range) | ✗ Keep | No nix wrapper for POSIX `fcntl` locks |
| 17 | `errno` constants | ✓ Done | `nix::errno::Errno` |
| 18 | `CString` (execve raw pointers) | ✓ Done | `nix::unistd::execve` — CStr still needed, no raw ptr arrays |
| 18 | `CString` (strftime/strptime) | ✗ Keep | C function requires `*const c_char` |
| 18 | `CString` (user lookup) | ✓ Done | `User/Group::from_name(&str)` takes `&str` |
| 19 | `getppid` | ✓ Done | `nix::unistd::getppid()` |
| 20 | `libc::pause()` / `alarm()` | ✓ Done | `nix::unistd::pause()` / `alarm::set()` |
| 21 | `libc::getpid()` / `getpgrp()` / `raise()` | ✓ Done (pgsjc/) | `nix::unistd::getpid/getpgrp`, `nix::sys::signal::raise`; other packages: see §38 |
| 22 | `libc::signal()` for SIG_DFL/SIG_IGN | ✓ Done | `nix::sys::signal::SigAction` + `SigHandler::SigDfl/SigIgn` |
| 23 | `libc::sigaction` query-only | ✗ Keep | nix always installs; null-newact query has no nix equivalent |
| 24 | `libc::__errno_location()` | ✗ Keep | No rustix/nix errno read/write |
| 25 | `O_ASYNC` / `F_SETOWN` fcntl | ✗ Keep | Not wrapped by rustix or nix |
| 26 | SysV IPC full suite (`ftok`, `msgget/snd/rcv/ctl`, `semget/op/ctl`, `shmget/at/dt/ctl`) | ✗ Keep | nix 0.29–0.31 has no SysV IPC; all alternatives abandoned or partial |
| 27 | `libc::iovec` for io_uring | ✗ Keep | io-uring crate `register_buffers` requires `libc::iovec` |
| 28 | `libc::close` post-fork | ✗ Keep | Raw fd integers from pipe2; RAII not applicable here |
| 29 | `libc::getaddrinfo` / `freeaddrinfo` | ✗ Keep | No nix wrapper for address resolution |
| 30 | `SOCK_STREAM`/`AF_INET` raw constants | ✗ Keep | lib.rs helper uses raw libc socket API throughout |
| 31 | `libc::syslog` / `openlog` / `closelog` | ✗ Keep | Not wrapped by rustix or nix |
| 32 | `libc::sched_setscheduler` / `sched_param` | ✗ Keep | nix wraps affinity/yield only, not policy |
| 33 | `libc::clone_args` / `SYS_clone3` | ✗ Keep | clone3(2) not wrapped by any stable Rust crate |
| 34 | `SYS_process_madvise` | ✗ Keep | process_madvise(2) not in rustix/nix |
| 35 | `extern "C" fn` signal handler ABI | ✗ Keep | C ABI signature always requires `libc::c_int` |
| 36 | `libc::kill` with POSIX signals | ~ Partial | `nix::sys::signal::raise(Signal)` for self-kill; keep libc for RT signals (§40) |
| 37 | `libc::waitpid` | ~ Partial | `nix::sys::wait::waitpid(Option<Pid>, …)` in procexec/pidfd; keep libc in svsem |
| 38 | `libc::getpid()` remaining call sites | ~ Partial | `nix::unistd::getpid()` outside signal handlers; keep libc inside handlers and SysV files |
| 39 | `libc::getppid()` / `libc::getuid()` remaining | ✓ Replace | `nix::unistd::getppid/getuid` in seccomp files |
| 40 | `libc::SIGRTMIN()` real-time signal numbers | ✗ Keep | Dynamic range not in nix `Signal` enum |
| 41 | `libc::prctl` zero-signal reset | ✗ Keep | nix `set_pdeathsig` requires typed `Signal`; 0 cannot clear via nix |
| 42 | `libc::statvfs64` | ✗ Keep | rustix exposes `statfs(2)` only; no `statvfs(3)` wrapper anywhere |
| 43 | Unnamed POSIX semaphores (`sem_init` etc.) | ✗ Keep | No nix 0.29 wrapper |
| 44 | Named POSIX semaphores (`sem_open` etc.) | ✗ Keep | No nix 0.29–0.31 wrapper; entire psem/ crate uses libc |
| 45 | POSIX mqueues `mq_open/send/recv` | ✓ Done | `nix::mqueue`; `mq_notify` ✗ Keep — absent from nix 0.29 |
