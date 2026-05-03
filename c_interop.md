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

## Summary

| # | Category | Status | Action |
|---|---|---|---|
| 1 | `libc::write` in signal handlers | ✗ Keep | Async-signal-safety; no alternative |
| 2 | `libc::_exit` after fork | ✗ Keep | Must skip Drop/atexit; no alternative |
| 3 | `sbrk` / `malloc` / `free` | ✗ Keep | No wrapper; pedagogically required |
| 4 | `sysconf` | ~ Partial | Replace `_SC_PAGESIZE`/`_SC_CLK_TCK` with rustix::param |
| 5 | `fpathconf` | ✓ Replace | `nix::unistd::fpathconf(fd, PathconfVar)` |
| 6 | `strftime`/`strptime`/`localtime_r` | ✗ Keep | No Rust stdlib equivalent |
| 7 | `times(2)` | ✗ Keep | No rustix/nix wrapper |
| 8 | `nanosleep` | ✗ Keep | Remainder-on-EINTR needs raw pointer |
| 9 | `clock_nanosleep` | ✓ Replace | `nix::time::clock_nanosleep(…)` |
| 10 | `setitimer` / `itimerval` | ✗ Keep | No nix wrapper for setitimer |
| 11 | `mlockall` / `munlockall` | ✓ Replace | `rustix::mm::mlockall/munlockall` |
| 12 | passwd DB (lookup) | ✓ Replace | `nix::unistd::User/Group::from_name` |
| 12 | passwd DB (iteration) | ✗ Keep | No nix wrapper for `getpwent` |
| 13 | `sigsuspend` | ✓ Replace | `nix::sys::signal::SigSet::suspend()` |
| 13 | `sigwaitinfo` | ✗ Keep | No nix wrapper |
| 14 | `signalfd` | ✓ Replace | `nix::sys::signalfd::SignalFd` |
| 15 | `SYS_close_range` | ✗ Keep | No rustix/nix wrapper |
| 16 | `flock` struct (byte-range) | ✗ Keep | No nix wrapper for POSIX `fcntl` locks |
| 17 | `errno` constants | ✓ Replace | `rustix::io::Errno` associated constants |
| 18 | `CString` (execve) | ~ Partial | Switch to `nix::unistd::execve` + `&CStr` |
| 18 | `CString` (strftime/strptime) | ✗ Keep | C function requires `*const c_char` |
| 18 | `CString` (user lookup) | ✓ Replace | `User/Group::from_name(&str)` takes `&str` |
| 19 | `getppid` | ✓ Replace | `nix::unistd::getppid()` |
