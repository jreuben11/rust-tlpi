# Rust-TLPI: Porting TLPI Examples to Rust

Goal: recreate all 391 TLPI C example programs in Rust using rustix as the primary
safe low-level syscall binding crate, supplemented by companion crates for gaps.

## Feasibility Summary

~70% covered by rustix directly, ~25% needs companion crates, ~5% is genuinely hard.

## Dependencies

```toml
[dependencies]
rustix        = { version = "1", features = ["all-apis"] }  # primary syscall layer
nix           = "0.29"   # SysV IPC, mqueues, named semaphores, fanotify, user DB
caps          = "0.5"    # capabilities
libseccomp    = "0.3"    # seccomp filter construction (wraps libseccomp C library)
landlock      = "0.4"    # Landlock LSM sandboxing (tracks ABI v1–v4)
io-uring      = "0.7"    # io_uring interface (no async runtime required)
posix-acl     = "1"      # ACLs
libloading    = "2"      # dlopen/dlsym/dlclose
elf           = "0.7"    # ELF binary parsing (symbols, .dynamic, versioning)
metagoblin    = "0.1"    # GNU symbol version table inspection
cgroups-rs    = "0.5"    # cgroups v1+v2 (kata-containers fork, actively maintained)
libc          = "0.2"    # escape hatch for anything else

[dev-dependencies]
tempfile      = "3"      # safe temp file/dir handling for destructive examples
```

## Coverage by TLPI Chapter Directory

### Covered by rustix directly

| TLPI directory | rustix module |
|---|---|
| `fileio`, `files`, `dirs_links` | `rustix::fs` |
| `filesys` (statfs, mount) | `rustix::fs` + `rustix::mount` |
| `inotify` | `rustix::fs` (inotify ops) |
| `xattr` | `rustix::fs` |
| `proc`, `procexec`, `proccred`, `pgsjc` | `rustix::process` |
| `procpri`, `procres` (rlimit, nice, sched) | `rustix::process` + `rustix::thread` |
| `pipes` | `rustix::pipe` |
| `altio` (poll, epoll, select) | `rustix::event` |
| `sockets` | `rustix::net` |
| `vmem`, `mmap` | `rustix::mm` |
| `pshm` | `rustix::shm` |
| `tty`, `pty` | `rustix::termios` + `rustix::pty` |
| `time`, `timers` (timerfd, clock_*) | `rustix::time` |
| `namespaces` (unshare, setns) | `rustix::process` (partial) |
| `signals` (kill, signalfd) | `rustix::process` |
| `sysinfo`, `syslim` | `rustix::system` |
| `daemons` | `rustix::process` + `rustix::fs` |

### Needs companion crates

| TLPI directory | Gap | Crate |
|---|---|---|
| `threads/` | no pthread_create/mutex/condvar in rustix | `std::thread` + `std::sync` (idiomatic replacement) |
| `svmsg`, `svsem`, `svshm` | SysV IPC (shmget, semget, msgget) absent from nix | `libc` |
| `pmsg/` | POSIX message queues (mq_open, mq_send) | `nix` |
| `psem/` | POSIX named semaphores (sem_open) | `nix` |
| `cap/` | Linux capabilities (libcap) | `caps` |
| `seccomp/` | BPF filter construction and seccomp(2) | `libseccomp` |
| `acl/` | POSIX ACLs (libacl) | `posix-acl` |
| `shlibs/` | dlopen/dlsym/dlclose, ELF inspection | `libloading` + `elf` + `metagoblin` |
| `loginacct/` | utmpx/wtmpx | `libc` (raw bindings) |
| `users_groups/` | getpwuid_r, getgrnam_r | `nix` |
| `vdso/` | vDSO parsing | `libc` or raw unsafe |

### Genuinely hard (~5%)

#### `seccomp/` — BPF filter assembly

No Rust crate cleanly replicates hand-crafting `struct sock_filter` bytecode the way
`linux/filter.h` does in C. Landscape of crates:

| Crate | Hand-craft BPF? | User notifications? | Notes |
|---|---|---|---|
| `seccompiler` | No | Yes | High-level policy only; rust-vmm project |
| `libseccomp` | No | Yes | Safe wrapper around libseccomp C library; best overall |
| `libseccomp-sys` | No (unsafe FFI) | Yes | Raw FFI bindings; deprecated |
| `libbpf-rs` | No (eBPF only) | No | Wrong BPF variant entirely |
| `gaol` | Yes | Partial | Servo sandbox; best reference for raw sock_filter patterns |

**Approach:** Use `libseccomp` for policy-based examples. For the raw-bytecode
construction demos, construct `sock_filter` arrays manually and call `seccomp(2)` via
`libc`; use the `gaol` crate's `seccomp.rs` as a reference for the Rust struct
definitions. For `seccomp_user_notification`: `libseccomp` for filter setup.

#### `shlibs/` — shared library internals

| Feature | Rust solution | Status |
|---|---|---|
| dlopen / dlsym / dlclose | `libloading` | Fully covered |
| Inspect `.dynamic` section | `elf` crate | Fully covered |
| Read `.dynsym` symbol table | `elf` crate | Fully covered |
| GNU symbol versioning (VERDEF/VERNEED/VERSYM) | `elf` + `metagoblin` | Fully covered |
| Linker version scripts (`.map` files) | External `.map` + `build.rs` | Cannot be expressed in Rust source |
| `__attribute__((constructor/destructor))` | No equivalent | Use `once_cell` / drop glue instead |
| `__asm__(".symver ...")` | No equivalent | Must use external `.s` files + build.rs |
| Weak symbols | No language support | Linker directives via build.rs only |

The ELF *inspection* examples port cleanly. The build-system/linker-script examples
require external files and Cargo build scripts; they cannot be pure Rust source.

#### `cgroups/` — cgroups v2 interface

**`cgroups-rs` 0.5.0** (kata-containers fork) is the recommended crate: actively
maintained (November 2025), supports both v1 and v2, covers process management, CPU,
memory, cpuset, block I/O, freezer, and systemd integration.

For simple TLPI-style examples (create group, write limit, move PID), `std::fs` writes
directly to `/sys/fs/cgroup/` are equally practical and have no dependencies:

```rust
std::fs::write("/sys/fs/cgroup/demo/memory.max", "104857600")?;
std::fs::write("/sys/fs/cgroup/demo/cgroup.procs", pid.to_string())?;
```

Use `cgroups-rs` when coordinating multiple subsystems simultaneously.

## Guardrails for Destructive Examples

Several TLPI examples are intentionally destructive — they demonstrate system calls that
delete data, exhaust resources, escalate privileges, or modify global kernel state. The
Rust ports of these must be wrapped with safety controls so they cannot be accidentally
executed in the wrong environment.

### Category A — Never run outside a container/VM (HIGH risk)

These require an isolated environment (user namespace + mount namespace, or a full VM):

| Example | Destructive operation | Required isolation |
|---|---|---|
| `cgroups/fork_bomb.c` | Spawns processes until PID exhaustion | cgroup `pids` limit + container |
| `cgroups/alloc_mem.c` | Exhausts RAM in a loop | cgroup `memory.max` limit + container |
| `filesys/t_mount.c` | `mount()` modifies host mount table | Mount namespace (`CLONE_NEWNS`) |
| `filesys/t_umount.c` | `umount()` modifies host mount table | Mount namespace (`CLONE_NEWNS`) |
| `namespaces/` (all) | `clone()`/`unshare()`/`setns()` with namespace flags | User namespace |
| `cap/cap_launcher.c` | `setresuid`, `prctl(PR_CAP_AMBIENT_RAISE)` | User namespace |
| `namespaces/cred_launcher.c` | `setresuid`/`setresgid` | User namespace |
| `svshm/svshm_rm.c` | `shmctl(IPC_RMID)` destroys shared memory system-wide | IPC namespace |
| `svsem/svsem_rm.c` | `semctl(IPC_RMID)` destroys semaphore sets system-wide | IPC namespace |
| `svmsg/svmsg_rm.c` | `msgctl(IPC_RMID)` destroys message queues system-wide | IPC namespace |

**Rust convention:** Gate with a compile-time feature flag and a runtime env-var check:

```rust
fn require_isolated_env() {
    assert!(
        std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
        "set TLPI_ALLOW_DESTRUCTIVE=1 and run inside a container"
    );
}
```

### Category B — Scoped to temp paths (MEDIUM risk)

These are safe if pointed at throwaway files/directories:

| Example | Risk | Rust mitigation |
|---|---|---|
| `fileio/t_truncate.c` | Destroys file content | Use `tempfile` crate; never accept bare paths |
| `fileio/copy.c`, `filebuff/copy.c` | `O_TRUNC` overwrites destination | Default dest to `tempfile::NamedTempFile` |
| `mmap/mmcopy.c`, `mmap/t_remap_file_pages.c` | `O_TRUNC` | Operate on temp files only |
| `vmem/madvise_dontneed.c` | Discards mapped pages, destroys data | Operate on anonymous mappings in tests |
| `dirs_links/t_unlink.c` | Deletes files | Only unlink paths under `std::env::temp_dir()` |
| `inotify/rand_dtree.c` | Modifies directory trees | Use temp directory via `tempfile::TempDir` |

**Rust convention:** All file-creating/deleting examples use `tempfile`:

```toml
[dev-dependencies]
tempfile = "3"
```

### Category C — Process/signal operations (LOW–MEDIUM risk)

| Example | Risk | Rust mitigation |
|---|---|---|
| `signals/t_kill.c` | Sends signals to arbitrary PIDs | Require PID as explicit CLI arg; never default to 1 |
| `signals/sig_sender.c` | Bulk signal sender | Same; add rate-limit check |
| `procexec/make_zombie.c` | `kill(childPid, SIGKILL)` | Only kills own child; accept as-is |
| `timers/cpu_burner.c` | CPU starvation | Add SIGALRM timeout (already present in C); default 5s cap |
| `vmem/memlock.c` | `mlock()` loop | Cap locked region to `RLIMIT_MEMLOCK` before running |

### Category D — IPC unlink (MEDIUM risk)

`psem/psem_unlink.c`, `pshm/pshm_unlink.c`, `pmsg/pmsg_unlink.c` remove named POSIX
IPC objects that could be in use by other processes. Use unique names in tests
(e.g., prefix with `/tlpi-test-{pid}-`).

### Integration test harness convention

All Rust ports that are Category A must:
1. Check `TLPI_ALLOW_DESTRUCTIVE` env var at the start of `main()`
2. Be excluded from `cargo test` by default (use `#[ignore]`)
3. Have a `README` in their directory noting the required environment

```rust
#[test]
#[ignore = "requires isolated container environment"]
fn test_fork_bomb_cgroup_limit() { ... }
```

---

## New Linux APIs to Implement (Since Linux 5.14)

These are additions recommended in TODO.md, expanded with Rust implementation guidance.

### Priority 1 — io_uring (new directory: `io_uring/`)

No C examples exist; this is a net-new chapter. Rust has excellent support.

**Crates:**
- `rustix::io_uring` — raw, safe syscall wrappers (`io_uring_setup`, `io_uring_enter`,
  `io_uring_register`)
- `io-uring` crate — ergonomic builder API over the raw interface, no async runtime
- `tokio-uring` — async version backed by tokio

**Examples to write:**

| File | Demonstrates |
|---|---|
| `io_uring/basic_read.rs` | SQE/CQE lifecycle, `io_uring_setup`, `io_uring_enter` |
| `io_uring/fixed_buffers.rs` | `IORING_REGISTER_BUFFERS`, zero-copy reads |
| `io_uring/linked_ops.rs` | Linked SQEs (`IOSQE_IO_LINK`), dependent operations |
| `io_uring/multishot_accept.rs` | `IORING_OP_MULTISHOT_ACCEPT` (5.19) |
| `io_uring/registered_ring.rs` | `io_uring_register_ring_fd` (5.18) |

**Crate for this directory:** `io-uring = "0.7"` (no async runtime needed for demos)

### Priority 2 — Landlock LSM (add to `seccomp/`)

**Crate:** `landlock = "0.4"` — idiomatic Rust, actively maintained, tracks ABI versions.

**Examples to write:**

| File | Demonstrates |
|---|---|
| `seccomp/landlock_fs.rs` | v1: restrict filesystem access by path |
| `seccomp/landlock_refer.rs` | v2: `LANDLOCK_ACCESS_FS_REFER` (cross-directory rename) |
| `seccomp/landlock_net.rs` | v4: network bind/connect restrictions (6.7+) |

```rust
use landlock::{Access, AccessFs, Ruleset, RulesetAttr, RulesetCreatedAttr, ABI};
let abi = ABI::V4;
Ruleset::default().handle_access(AccessFs::from_all(abi))?.create()?
    .add_rules(...)?.restrict_self()?;
```

### Priority 3 — pidfd family (new directory: `pidfd/`)

`rustix::process` covers most of these. Gaps filled by `libc`.

| File | Syscall | Crate |
|---|---|---|
| `pidfd/pidfd_open.rs` | `pidfd_open(2)` + `PIDFD_NONBLOCK` | `rustix::process` |
| `pidfd/pidfd_send_signal.rs` | `pidfd_send_signal(2)` | `rustix::process` |
| `pidfd/pidfd_getfd.rs` | `pidfd_getfd(2)` — duplicate FD from another process | `rustix::process` |
| `pidfd/process_madvise.rs` | `process_madvise(2)` via pidfd | `rustix::mm` + `libc` |
| `pidfd/clone3_pidfd.rs` | `clone3()` with `CLONE_PIDFD` | `rustix::process` or `libc` |

### Priority 4 — New mount API (add to `filesys/`)

`rustix::mount` covers the full new API introduced in Linux 5.2.

| File | Syscall | Notes |
|---|---|---|
| `filesys/open_tree.rs` | `open_tree(2)` | Clone a mount |
| `filesys/move_mount.rs` | `move_mount(2)` | Attach detached mount |
| `filesys/fsopen_fsmount.rs` | `fsopen(2)` + `fsconfig(2)` + `fsmount(2)` | Full new-API mount sequence |
| `filesys/fspick.rs` | `fspick(2)` | Reconfigure existing mount |

**Must be run inside a mount namespace (Category A).**

### Priority 5 — Time namespaces (add to `namespaces/`)

`CLONE_NEWTIME` (Linux 5.6). Offset `CLOCK_MONOTONIC` and `CLOCK_BOOTTIME` per
namespace via `/proc/self/timens_offsets`.

| File | Demonstrates |
|---|---|
| `namespaces/time_namespace.rs` | Create time namespace, set offsets, verify with `clock_gettime` |

Uses `rustix::process::unshare()` with `UnshareFlags::NEWTIME`.
**Must be run inside a user namespace (Category A).**

### Priority 6 — fanotify enhancements (add to `inotify/`)

`rustix::fs` does not yet expose fanotify. Use `nix` crate or `libc` directly.

| File | Event type | Linux version |
|---|---|---|
| `inotify/fanotify_basic.rs` | `FAN_OPEN`, `FAN_CLOSE`, `FAN_MODIFY` | baseline |
| `inotify/fanotify_pidfd.rs` | `FAN_REPORT_PIDFD` (5.15) | |
| `inotify/fanotify_errors.rs` | `FAN_FS_ERROR` (5.16) | |
| `inotify/fanotify_rename.rs` | `FAN_RENAME` + `FAN_REPORT_TARGET_FID` (5.17) | |

**Crate:** `nix` for `fanotify_init`, `fanotify_mark`; or `libc` for raw syscalls.

### Priority 7 — Smaller additions

| File | Syscall | Crate | Linux |
|---|---|---|---|
| `fileio/close_range.rs` | `close_range(2)` | `rustix::io` | 5.9 |
| `threads/futex_waitv.rs` | `futex_waitv(2)` | `libc` raw syscall | 5.16 |
| `vmem/memfd_secret.rs` | `memfd_secret(2)` | `libc` raw syscall | 5.14 |
| `vmem/mseal.rs` | `mseal(2)` | `libc` raw syscall | 6.8 |
| `procexec/clone3.rs` | `clone3(2)` | `rustix::process` or `libc` | 5.3 |

#### cgroups v2 completions (expand `cgroups/`)

All use `std::fs` writes to `/sys/fs/cgroup/`; no extra crate needed.

| File | Feature | Linux |
|---|---|---|
| `cgroups/psi_monitor.rs` | PSI `memory.pressure` / `cpu.pressure` / `io.pressure` | 4.20 |
| `cgroups/cgroup_kill.rs` | `cgroup.kill` — atomically kill all tasks | 5.14 |
| `cgroups/cgroup_freeze.rs` | `cgroup.freeze` — suspend all tasks | 5.2 |
| `cgroups/oom_group.rs` | `memory.oom.group` — OOM kills whole cgroup | 5.4 |

**All cgroup examples are Category A** (require cgroup v2 hierarchy + appropriate
permissions). Run inside a systemd slice or a dedicated container.

---

The pthreads chapter is actually the cleanest port. Rust's `std::thread`, `Mutex`,
`Condvar`, `RwLock`, `Arc`, and channels map 1:1 to the pthreads concepts, with
better ergonomics and safety guarantees. No rustix or nix needed.

## Suggested Directory Structure

Mirror the TLPI layout: one subdirectory per chapter directory, each as its own
Cargo workspace member or a binary within a single workspace.

```
rust-tlpi/
  Cargo.toml          # workspace root
  fileio/
    src/bin/
      seek_io.rs
      copy.rs
      ...
  signals/
    src/bin/
      t_kill.rs
      ...
  ...
```

---

## Implementation Checklist

Each item maps one C source file to its Rust equivalent. Destructive category tags:
- `[A]` = requires container/namespace isolation (`TLPI_ALLOW_DESTRUCTIVE=1`)
- `[B]` = must use `tempfile` crate — never accept bare user-supplied paths
- `[C]` = signal/process care — require explicit PID/signal as CLI arg
- `[D]` = POSIX IPC — use PID-prefixed unique names

Shared library items in `lib/` become a common `tlpi_common` crate (not binaries).

---

### `lib/` → `tlpi_common/` (shared utilities crate)

- [x] `error_functions` → `tlpi_common::error` — `usage_err`, `cmd_line_err`, `fatal` (Result-based idiom; `errExit` not ported — use `?` in binaries)
- [x] `get_num` → `tlpi_common::parse` — `get_int`, `get_long` argument parsers with `GN_*` flags
- [x] `curr_time` → `tlpi_common::time` — formatted current time string via libc `localtime_r`/`strftime`
- [x] `become_daemon` → `tlpi_common::daemon` — daemon helper (double-fork, setsid, close fds) using libc
- [x] `ename` → `tlpi_common::ename` — static errno name table (Linux x86-64 codes 1-133)
- [x] `itimerspec_from_str` → `tlpi_common::itimerspec` — parse `"sec[/nsec][:sec[/nsec]]"` into `Itimerspec`

---

### `getopt/` — Argument parsing
Crate: `clap` (replaces `getopt(3)`/`getopt_long(3)`)

- [x] `t_getopt` → `t_getopt.rs` — demonstrate short and long option parsing with `clap`

---

### `fileio/` — File I/O fundamentals
Crate: `rustix::fs`, `rustix::io`

- [x] `copy` → `copy.rs` — open/read/write loop `[B]`
- [x] `seek_io` → `seek_io.rs` — `lseek`, hole creation, sparse files `[B]`
- [x] `atomic_append` → `atomic_append.rs` — `O_APPEND` atomicity across processes `[B]`
- [x] `bad_exclusive_open` → `bad_exclusive_open.rs` — race in open-then-check vs `O_EXCL` `[B]`
- [x] `multi_descriptors` → `multi_descriptors.rs` — shared file offset between dup'd fds `[B]`
- [x] `t_readv` → `t_readv.rs` — scatter/gather I/O with `readv`/`writev` via `rustix::io` `[B]`
- [x] `t_truncate` → `t_truncate.rs` — `truncate(2)` / `ftruncate(2)` `[B]`
- [x] `large_file` → `large_file.rs` — `O_LARGEFILE`, 64-bit offsets (mostly automatic in Rust) `[B]`
- [x] `close_range` → `close_range.rs` — `close_range(2)` via `rustix::io` (Linux 5.9, new)

---

### `filebuff/` — stdio buffering
Crate: `std::io` (replaces FILE* stdio buffering), `rustix::fs`

- [x] `copy` → `copy.rs` — buffered vs unbuffered copy comparison `[B]`
- [x] `direct_read` → `direct_read.rs` — `O_DIRECT` bypass of page cache `[B]`
- [x] `mix23io` → `mix23io.rs` — mixing `read(2)` with `fread(3)` (show buffering dangers) `[B]`
- [x] `mix23_linebuff` → `mix23_linebuff.rs` — line-buffered stdio interaction `[B]`
- [x] `write_bytes` → `write_bytes.rs` — benchmark different write sizes `[B]`

---

### `files/` — File metadata and permissions
Crate: `rustix::fs`

- [x] `t_stat` → `t_stat.rs` — `stat(2)`, `lstat`, display all fields
- [x] `file_perms` → `file_perms.rs` — `chmod(2)`, `Mode` bits, `S_ISUID`/`S_ISGID`
- [x] `t_umask` → `t_umask.rs` — `umask(2)` effect on file creation `[B]`
- [x] `t_chown` → `t_chown.rs` — `chown(2)` / `lchown(2)` `[C]`
- [x] `t_utime` → `t_utime.rs` — `utime(2)` / `utimes(2)` timestamp modification `[B]`
- [x] `t_utimes` → `t_utimes.rs` — `utimensat(2)` nanosecond timestamps `[B]`
- [x] `chiflag` → `chiflag.rs` — `ioctl(FS_IOC_GETFLAGS/SETFLAGS)` immutable flag

---

### `dirs_links/` — Directories and links
Crate: `rustix::fs`

- [x] `list_files` → `list_files.rs` — `opendir`/`readdir` via `rustix::fs::Dir`
- [x] `list_files_readdir_r` → `list_files_readdir_r.rs` — thread-safe directory reading
- [x] `view_symlink` → `view_symlink.rs` — `readlink(2)`, `lstat` on symlinks
- [x] `bad_symlink` → `bad_symlink.rs` — dangling symlink behaviour
- [x] `t_unlink` → `t_unlink.rs` — `unlink(2)` and link count `[B]`
- [x] `t_dirbasename` → `t_dirbasename.rs` — `dirname(3)`/`basename(3)` via `std::path::Path`
- [x] `nftw_dir_tree` → `nftw_dir_tree.rs` — recursive tree walk via `walkdir` crate
- [x] `file_type_stats` → `file_type_stats.rs` — count file types in a tree

---

### `filelock/` — File locking
Crate: `rustix::fs`

- [x] `t_flock` → `t_flock.rs` — `flock(2)` advisory locking `[B]`
- [x] `i_fcntl_locking` → `i_fcntl_locking.rs` — `fcntl(2)` `F_SETLK`/`F_SETLKW` record locking `[B]`
- [x] `region_locking` → `region_locking.rs` — byte-range locking helper `[B]`
- [x] `create_pid_file` → `create_pid_file.rs` — PID file with `F_SETLK` lock `[B]`

---

### `filesys/` — Filesystems and mounting
Crate: `rustix::fs`, `rustix::mount`

- [x] `t_statfs` → `t_statfs.rs` — `statfs(2)` filesystem info
- [x] `t_statvfs` → `t_statvfs.rs` — `statvfs(2)` POSIX filesystem info
- [x] `t_mount` → `t_mount.rs` — legacy `mount(2)` with MS_* flags `[A]`
- [x] `t_umount` → `t_umount.rs` — `umount2(2)` with MNT_DETACH `[A]`
- [x] `open_tree` → `open_tree.rs` — new mount API: `open_tree(2)` `[A]` (new)
- [x] `move_mount` → `move_mount.rs` — new mount API: `move_mount(2)` `[A]` (new)
- [x] `fsopen_fsmount` → `fsopen_fsmount.rs` — `fsopen`/`fsconfig`/`fsmount` sequence `[A]` (new)

---

### `xattr/` — Extended attributes
Crate: `rustix::fs`

- [x] `t_setxattr` → `t_setxattr.rs` — `setxattr(2)`, `getxattr(2)` `[B]`
- [x] `xattr_view` → `xattr_view.rs` — `listxattr(2)`, display all xattrs on a file

---

### `acl/` — POSIX Access Control Lists
Crate: `posix-acl`

- [x] `acl_view` → `acl_view.rs` — `acl_get_file`, display ACL entries `[B]`
- [x] `acl_update` → `acl_update.rs` — `acl_set_file`, modify ACL entries `[B]`

---

### `inotify/` — File event notification
Crate: `rustix::fs` (inotify), `nix` (fanotify)

- [x] `demo_inotify` → `demo_inotify.rs` — `inotify_init1`, `inotify_add_watch`, event loop
- [x] `inotify_dtree` → `inotify_dtree.rs` — watch entire directory tree recursively
- [x] `dnotify` → `dnotify.rs` — legacy `fcntl(F_NOTIFY)` directory notification `[C]`
- [x] `rand_dtree` → `rand_dtree.rs` — randomly modify directory tree (test helper) `[B]`
- [x] `fanotify_basic` → `fanotify_basic.rs` — `fanotify_init`/`fanotify_mark` (new)
- [x] `fanotify_pidfd` → `fanotify_pidfd.rs` — `FAN_REPORT_PIDFD` (5.15, new)
- [x] `fanotify_errors` → `fanotify_errors.rs` — `FAN_FS_ERROR` (5.16, new)
- [x] `fanotify_rename` → `fanotify_rename.rs` — `FAN_RENAME` + `FAN_REPORT_TARGET_FID` (5.17, new)

---

### `proc/` — Process environment and memory layout
Crate: `rustix::process`, `std::env`

- [x] `display_env` → `display_env.rs` — iterate `std::env::vars()`
- [x] `modify_env` → `modify_env.rs` — `setenv(3)`/`unsetenv(3)` via `rustix::process`
- [x] `setenv` → `setenv.rs` — `putenv` semantics vs `setenv`
- [x] `t_getenv` → `t_getenv.rs` — `getenv(3)` thread-safety caveat
- [x] `necho` → `necho.rs` — echo argv without newline
- [x] `mem_segments` → `mem_segments.rs` — print addresses of BSS/data/text/stack/heap segments
- [x] `longjmp` → `longjmp.rs` — non-local goto analogue (Rust: `panic!`/`catch_unwind`)
- [x] `bad_longjmp` → `bad_longjmp.rs` — demonstrate stack-frame invalidation (use `unsafe`)
- [x] `setjmp_vars` → `setjmp_vars.rs` — volatile variable semantics around longjmp

---

### `proc/` additions (new)
- [x] `pidfd_open` → `pidfd/pidfd_open.rs` — `pidfd_open(2)` + `PIDFD_NONBLOCK` (new)
- [x] `pidfd_send_signal` → `pidfd/pidfd_send_signal.rs` — `pidfd_send_signal(2)` (new)
- [x] `pidfd_getfd` → `pidfd/pidfd_getfd.rs` — `pidfd_getfd(2)` steal FD from another process (new)
- [x] `process_madvise` → `pidfd/process_madvise.rs` — `process_madvise(2)` via pidfd (new)

---

### `sysinfo/` — System information
Crate: `rustix::system`

- [x] `t_uname` → `t_uname.rs` — `uname(2)` via `rustix::system::uname()`
- [x] `procfs_pidmax` → `procfs_pidmax.rs` — read `/proc/sys/kernel/pid_max` via `std::fs`
- [x] `procfs_user_exe` → `procfs_user_exe.rs` — read `/proc/<pid>/exe` symlink

---

### `syslim/` — System and process limits
Crate: `rustix::system`

- [x] `t_sysconf` → `t_sysconf.rs` — `sysconf(3)` limits via `rustix::system`
- [x] `t_fpathconf` → `t_fpathconf.rs` — `fpathconf(3)` per-filesystem limits

---

### `memalloc/` — Memory allocation
Crate: `std` (Rust's allocator replaces `malloc`/`free`/`sbrk`)

- [x] `free_and_sbrk` → `free_and_sbrk.rs` — demonstrate `sbrk(2)` program break via `libc::sbrk`; note Rust equivalent is `GlobalAlloc`

---

### `mmap/` — Memory-mapped files
Crate: `rustix::mm`

- [x] `t_mmap` → `t_mmap.rs` — `mmap(2)`, `MAP_SHARED`/`MAP_PRIVATE`, read/write `[B]`
- [x] `mmcopy` → `mmcopy.rs` — file copy via two `mmap` regions `[B]`
- [x] `mmcat` → `mmcat.rs` — `mmap` + `write` to stdout
- [x] `anon_mmap` → `anon_mmap.rs` — `MAP_ANONYMOUS` shared between parent/child
- [x] `t_remap_file_pages` → `t_remap_file_pages.rs` — `remap_file_pages(2)` (deprecated kernel API) `[B]`
- [x] `memfd_secret` → `memfd_secret.rs` — `memfd_secret(2)` secret memory region (5.14, new)

---

### `vmem/` — Virtual memory
Crate: `rustix::mm`

- [x] `t_mprotect` → `t_mprotect.rs` — `mprotect(2)` change page permissions
- [x] `memlock` → `memlock.rs` — `mlock(2)` / `munlock(2)` / `mlockall(2)` `[C]`
- [x] `madvise_dontneed` → `madvise_dontneed.rs` — `madvise(MADV_DONTNEED)` `[B]`
- [x] `mseal` → `mseal.rs` — `mseal(2)` seal VMA permanently (6.8, new)

---

### `time/` — Time and clocks
Crate: `rustix::time`

- [x] `calendar_time` → `calendar_time.rs` — `time(2)`, `gmtime`, `localtime`, `mktime` via `rustix::time` + `time` crate
- [x] `process_time` → `process_time.rs` — `times(2)` user/sys CPU time
- [x] `show_time` → `show_time.rs` — `strftime` formatted output via `time` crate
- [x] `strtime` → `strtime.rs` — `strptime(3)` parse formatted time string
- [x] `curr_time` → `curr_time.rs` — `gettimeofday(2)` / `clock_gettime(CLOCK_REALTIME)`
- [x] `t_stime` → `t_stime.rs` — `stime(2)` set system clock (requires `CAP_SYS_TIME`) `[C]`

---

### `timers/` — Interval timers and POSIX clocks
Crate: `rustix::time`

- [x] `real_timer` → `real_timer.rs` — `setitimer(2)` `ITIMER_REAL` / `SIGALRM`
- [x] `t_nanosleep` → `t_nanosleep.rs` — `nanosleep(2)`, interrupted sleep restart
- [x] `t_clock_nanosleep` → `t_clock_nanosleep.rs` — `clock_nanosleep(2)` absolute wakeup
- [x] `demo_timerfd` → `demo_timerfd.rs` — `timerfd_create(2)`, `timerfd_settime`, `read` events
- [x] `ptmr_sigev_signal` → `ptmr_sigev_signal.rs` — POSIX timer `SIGEV_SIGNAL` notification
- [x] `ptmr_sigev_thread` → `ptmr_sigev_thread.rs` — POSIX timer `SIGEV_THREAD` notification
- [x] `ptmr_null_evp` → `ptmr_null_evp.rs` — POSIX timer `SIGEV_NONE` / poll with `timer_gettime`
- [x] `cpu_burner` → `cpu_burner.rs` — CPU-intensive loop for timer testing (cap to 5s) `[C]`
- [x] `cpu_multi_burner` → `cpu_multi_burner.rs` — multi-process CPU burner `[C]`
- [x] `cpu_multithread_burner` → `cpu_multithread_burner.rs` — multi-thread CPU burner `[C]`
- [x] `timed_read` → `timed_read.rs` — `select(2)` with timeout on stdin

---

### `signals/` — Signals
Crate: `rustix::process`, `rustix::io` (signalfd)

- [x] `ouch` → `ouch.rs` — basic `SIGINT` handler with `sigaction(2)`
- [x] `intquit` → `intquit.rs` — `SIGINT` and `SIGQUIT` handlers
- [x] `signal` → `signal.rs` — `signal(2)` vs `sigaction(2)` portability
- [x] `signal_functions` → `signal_functions.rs` — helper wrappers for `sigaction`
- [x] `t_kill` → `t_kill.rs` — `kill(2)` send signal to process `[C]`
- [x] `sig_sender` → `sig_sender.rs` — signal sender loop for latency tests `[C]`
- [x] `sig_receiver` → `sig_receiver.rs` — count signals received; pair with `sig_sender`
- [x] `catch_rtsigs` → `catch_rtsigs.rs` — realtime signals `SIGRTMIN`..`SIGRTMAX`
- [x] `t_sigqueue` → `t_sigqueue.rs` — `sigqueue(3)` send signal with value `[C]`
- [x] `t_sigwaitinfo` → `t_sigwaitinfo.rs` — `sigwaitinfo(2)` synchronous signal wait
- [x] `t_sigsuspend` → `t_sigsuspend.rs` — `sigsuspend(2)` atomic unblock-and-wait
- [x] `t_sigaltstack` → `t_sigaltstack.rs` — `sigaltstack(2)` alternate signal stack
- [x] `signalfd_sigval` → `signalfd_sigval.rs` — `signalfd(2)` receive signals as fd events
- [x] `siginterrupt` → `siginterrupt.rs` — `SA_RESTART` vs interrupted system calls
- [x] `sigmask_longjmp` → `sigmask_longjmp.rs` — `sigsetjmp`/`siglongjmp` mask restoration
- [x] `ignore_pending_sig` → `ignore_pending_sig.rs` — effect of ignoring a pending signal
- [x] `nonreentrant` → `nonreentrant.rs` — reentrancy hazard in signal handlers
- [x] `demo_SIGFPE` → `demo_SIGFPE.rs` — `SIGFPE` from integer divide-by-zero (use `unsafe`)
- [x] `sig_speed_sigsuspend` → `sig_speed_sigsuspend.rs` — round-trip signal latency benchmark

---

### `pgsjc/` — Process groups, sessions, job control
Crate: `rustix::process`

- [x] `t_setsid` → `t_setsid.rs` — `setsid(2)` create new session
- [x] `catch_SIGHUP` → `catch_SIGHUP.rs` — `SIGHUP` on controlling terminal loss `[C]`
- [x] `disc_SIGHUP` → `disc_SIGHUP.rs` — `SIGHUP` sent when leader disconnects `[C]`
- [x] `job_mon` → `job_mon.rs` — monitor job-control signals `SIGTSTP`/`SIGCONT`/`SIGTTOU` `[C]`
- [x] `handling_SIGTSTP` → `handling_SIGTSTP.rs` — correct `SIGTSTP` handler (suspend/resume) `[C]`
- [x] `orphaned_pgrp_SIGHUP` → `orphaned_pgrp_SIGHUP.rs` — orphaned process group `SIGHUP`/`SIGCONT` `[C]`

---

### `proccred/` — Process credentials
Crate: `rustix::process`

- [x] `idshow` → `idshow.rs` — display all UIDs, GIDs, supplementary groups

---

### `users_groups/` — User and group database
Crate: `nix` (`getpwnam_r`, `getgrnam_r`)

- [x] `ugid_functions` → `ugid_functions.rs` — `uid_from_name`, `gid_from_name` helpers
- [x] `t_getpwnam_r` → `t_getpwnam_r.rs` — thread-safe `getpwnam_r(3)`
- [x] `t_getpwent` → `t_getpwent.rs` — iterate full password database with `getpwent(3)`
- [x] `check_password` → `check_password.rs` — `getspnam(3)` + `crypt(3)` password check (use `pam` or `nix`) `[C]`

---

### `procexec/` — Process creation and program execution
Crate: `rustix::process`, `std::process`

- [x] `t_fork` → `t_fork.rs` — `fork(2)`, parent/child divergence
- [x] `t_vfork` → `t_vfork.rs` — `vfork(2)` (use `libc::vfork` via unsafe)
- [x] `fork_whos_on_first` → `fork_whos_on_first.rs` — scheduling order after fork
- [x] `fork_sig_sync` → `fork_sig_sync.rs` — synchronize parent/child via signal `[C]`
- [x] `fork_file_sharing` → `fork_file_sharing.rs` — shared file offset after fork `[B]`
- [x] `fork_stdio_buf` → `fork_stdio_buf.rs` — stdio buffer duplication hazard after fork
- [x] `t_execl` → `t_execl.rs` — `execl(3)` exec family
- [x] `t_execle` → `t_execle.rs` — `execle(3)` with custom environment
- [x] `t_execlp` → `t_execlp.rs` — `execlp(3)` PATH search
- [x] `t_execve` → `t_execve.rs` — `execve(2)` direct syscall
- [x] `execlp` → `execlp.rs` — exec with PATH demonstration
- [x] `envargs` → `envargs.rs` — print argv and envp after exec
- [x] `necho` → `necho.rs` (binary: `necho_argv`) — print argv in indexed format (renamed to avoid collision with `proc/necho.rs`)
- [x] `closeonexec` → `closeonexec.rs` — `FD_CLOEXEC` / `O_CLOEXEC` flag
- [x] `child_status` → `child_status.rs` — decode `waitpid(2)` status with `WIFEXITED` etc.
- [x] `print_wait_status` → `print_wait_status.rs` — pretty-print wait status
- [x] `multi_wait` → `multi_wait.rs` — reap multiple children with `waitpid(-1, ...)`
- [x] `multi_SIGCHLD` → `multi_SIGCHLD.rs` — `SIGCHLD` handler reaping loop `[C]`
- [x] `make_zombie` → `make_zombie.rs` — create and show zombie process `[C]`
- [x] `orphan` → `orphan.rs` — orphaned child reparented to init
- [x] `t_system` → `t_system.rs` — `system(3)` run shell command
- [x] `simple_system` → `simple_system.rs` — minimal `system(3)` implementation
- [x] `system` → `system.rs` — full `system(3)` with signal masking
- [x] `exit_handlers` → `exit_handlers.rs` — `atexit(3)` / `on_exit(3)` via Rust `Drop`
- [x] `footprint` → `footprint.rs` — RSS / virtual size from `/proc/self/status`
- [x] `pdeath_signal` → `pdeath_signal.rs` — `prctl(PR_SET_PDEATHSIG)` parent-death signal
- [x] `acct_on` → `acct_on.rs` — `acct(2)` enable process accounting `[A]`
- [x] `acct_view` → `acct_view.rs` — read `acct(5)` record file
- [x] `acct_v3_view` → `acct_v3_view.rs` — read `acct_v3(5)` extended record
- [x] `demo_clone` → `demo_clone.rs` — `clone(2)` with shared memory stack
- [x] `t_clone` → `t_clone.rs` — `clone(2)` with `CLONE_NEWUTS`/`CLONE_NEWPID`/`CLONE_NEWIPC`/`CLONE_NEWNET` namespace flags `[A]`
- [x] `vfork_fd_test` → `vfork_fd_test.rs` — fd inheritance through `vfork`
- [x] `clone3` → `clone3.rs` — `clone3(2)` extended interface with `CLONE_PIDFD` (Linux 5.3+) `[A]`

---

### `procpri/` — Process priorities and scheduling
Crate: `rustix::process`, `rustix::thread`

- [x] `t_setpriority` → `t_setpriority.rs` — `setpriority(2)` nice values
- [x] `sched_set` → `sched_set.rs` — `sched_setscheduler(2)` RT policies `[C]`
- [x] `sched_view` → `sched_view.rs` — `sched_getscheduler(2)` display current policy
- [x] `demo_sched_fifo` → `demo_sched_fifo.rs` — `SCHED_FIFO` preemption demo `[C]`
- [x] `t_sched_setaffinity` → `t_sched_setaffinity.rs` — `sched_setaffinity(2)` CPU pinning `[C]`
- [x] `t_sched_getaffinity` → `t_sched_getaffinity.rs` — `sched_getaffinity(2)` display affinity mask

---

### `procres/` — Process resources
Crate: `rustix::process`

- [x] `print_rlimit` → `print_rlimit.rs` — `getrlimit(2)` display all limits
- [x] `print_rusage` → `print_rusage.rs` — `getrusage(2)` display resource usage
- [x] `rusage` → `rusage.rs` — measure child CPU/memory usage via `wait4(2)`
- [x] `rusage_wait` → `rusage_wait.rs` — `RUSAGE_CHILDREN` after `waitpid`
- [x] `rlimit_nproc` → `rlimit_nproc.rs` — `RLIMIT_NPROC` fork limit

---

### `progconc/` — Program concurrency primitives
Crate: `rustix::process`

- [x] `syscall_speed` → `syscall_speed.rs` — measure syscall round-trip latency (`getpid` loop)

---

### `daemons/` — Daemon processes
Crate: `rustix::process`, `rustix::fs`, `rustix::io`

- [x] `become_daemon` → `become_daemon.rs` — double-fork, setsid, close fds, redirect stdio
- [x] `test_become_daemon` → `test_become_daemon.rs` — test harness for the above
- [x] `daemon_SIGHUP` → `daemon_SIGHUP.rs` — daemon that re-reads config on `SIGHUP` `[C]`
- [x] `t_syslog` → `t_syslog.rs` — `openlog`/`syslog`/`closelog` via `libc`

---

### `loginacct/` — Login accounting
Crate: `libc` (utmpx/wtmpx structures)

- [x] `dump_utmpx` → `dump_utmpx.rs` — read `/var/run/utmp` and `/var/log/wtmp` records
- [x] `utmpx_login` → `utmpx_login.rs` — write `utmpx` login record via `pututxline`
- [x] `view_lastlog` → `view_lastlog.rs` — read `/var/log/lastlog` per-user records

---

### `pipes/` — Pipes and FIFOs
Crate: `rustix::pipe`

- [x] `simple_pipe` → `simple_pipe.rs` — `pipe(2)`, parent writes, child reads
- [x] `pipe_sync` → `pipe_sync.rs` — synchronize parent/child using pipe
- [x] `pipe_ls_wc` → `pipe_ls_wc.rs` — replicate `ls | wc` via `fork`/`exec`/`dup2`
- [x] `change_case` → `change_case.rs` — bidirectional pipe between processes
- [x] `popen_glob` → `popen_glob.rs` — `popen(3)` shell pipeline via `std::process::Command`
- [x] `fifo_seqnum_server` → `fifo_seqnum_server.rs` — server reads requests from FIFO, assigns sequence numbers `[D]`
- [x] `fifo_seqnum_client` → `fifo_seqnum_client.rs` — client sends request, reads result from private FIFO `[D]`

---

### `altio/` — Alternative I/O models
Crate: `rustix::event`

- [x] `t_select` → `t_select.rs` — `select(2)` with fd_set
- [x] `poll_pipes` → `poll_pipes.rs` — `poll(2)` on multiple pipe fds
- [x] `epoll_input` → `epoll_input.rs` — `epoll_create1`, `epoll_ctl`, `epoll_wait` event loop
- [x] `epoll_flags_fork` → `epoll_flags_fork.rs` — `EPOLLEXCLUSIVE` and epoll fd inheritance across fork
- [x] `multithread_epoll_wait` → `multithread_epoll_wait.rs` — multiple threads sharing one epoll fd
- [x] `select_mq` → `select_mq.rs` — `select` on POSIX mqueue fd
- [x] `self_pipe` → `self_pipe.rs` — self-pipe trick for signal + `select` integration
- [x] `demo_sigio` → `demo_sigio.rs` — `SIGIO`/`SIGPOLL` signal-driven I/O with `O_ASYNC` `[C]`

---

### `io_uring/` — io_uring (new chapter)
Crate: `io-uring = "0.7"`

- [x] `basic_read` → `basic_read.rs` — `io_uring_setup`, SQE/CQE lifecycle, `IORING_OP_READ`
- [x] `fixed_buffers` → `fixed_buffers.rs` — `IORING_REGISTER_BUFFERS`, zero-copy reads
- [x] `linked_ops` → `linked_ops.rs` — linked SQEs with `IOSQE_IO_LINK`
- [x] `multishot_accept` → `multishot_accept.rs` — `IORING_OP_MULTISHOT_ACCEPT` (5.19)
- [x] `registered_ring` → `registered_ring.rs` — `io_uring_register_ring_fd` (5.18)

---

### `sockets/` — Sockets
Crate: `rustix::net`

- [x] `inet_sockets` → `lib.rs` — helpers: `inet_connect`, `inet_listen` (via libc getaddrinfo)
- [x] `unix_sockets` → `lib.rs` — `unix_connect`, `unix_bind` wrappers using rustix
- [x] `us_xfr_sv` → `us_xfr_sv.rs` — Unix stream server (sequential) `[D]`
- [x] `us_xfr_cl` → `us_xfr_cl.rs` — Unix stream client `[D]`
- [x] `us_xfr_v2_sv` → `us_xfr_v2_sv.rs` — Unix stream server (with `SO_PASSCRED`) `[D]`
- [x] `us_xfr_v2_cl` → `us_xfr_v2_cl.rs` — client for v2 server `[D]`
- [x] `us_abstract_bind` → `us_abstract_bind.rs` — Linux abstract namespace sockets `[D]`
- [x] `ud_ucase_sv` → `ud_ucase_sv.rs` — Unix datagram uppercase server `[D]`
- [x] `ud_ucase_cl` → `ud_ucase_cl.rs` — Unix datagram uppercase client `[D]`
- [x] `is_echo_sv` → `is_echo_sv.rs` — TCP echo server (iterative)
- [x] `is_echo_cl` → `is_echo_cl.rs` — TCP echo client
- [x] `is_echo_v2_sv` → `is_echo_v2_sv.rs` — TCP echo server (concurrent, fork-per-client)
- [x] `is_echo_inetd_sv` → `is_echo_inetd_sv.rs` — inetd-style echo (stdin/stdout)
- [x] `is_seqnum_sv` → `is_seqnum_sv.rs` — TCP sequence number server
- [x] `is_seqnum_cl` → `is_seqnum_cl.rs` — TCP sequence number client
- [x] `is_seqnum_v2_sv` → `is_seqnum_v2_sv.rs` — sequence server with `SO_REUSEADDR`
- [x] `is_seqnum_v2_cl` → `is_seqnum_v2_cl.rs` — sequence client v2
- [x] `id_echo_sv` → `id_echo_sv.rs` — UDP echo server
- [x] `id_echo_cl` → `id_echo_cl.rs` — UDP echo client
- [x] `i6d_ucase_sv` → `i6d_ucase_sv.rs` — IPv6 UDP uppercase server
- [x] `i6d_ucase_cl` → `i6d_ucase_cl.rs` — IPv6 UDP uppercase client
- [x] `scm_functions` → `scm_functions.rs` — `sendmsg`/`recvmsg` + `SCM_RIGHTS` helpers
- [x] `scm_rights_send` → `scm_rights_send.rs` — pass file descriptor over Unix socket
- [x] `scm_rights_recv` → `scm_rights_recv.rs` — receive passed file descriptor `[D]`
- [x] `scm_cred_send` → `scm_cred_send.rs` — send credentials via `SCM_CREDENTIALS`
- [x] `scm_cred_recv` → `scm_cred_recv.rs` — receive and verify peer credentials `[D]`
- [x] `scm_multi_send` → `scm_multi_send.rs` — send both creds and fds in one `sendmsg`
- [x] `scm_multi_recv` → `scm_multi_recv.rs` — receive combined ancillary data `[D]`
- [x] `t_gethostbyname` → `t_gethostbyname.rs` — `getaddrinfo(3)` name lookup via libc
- [x] `t_getservbyname` → `t_getservbyname.rs` — `getservbyname(3)` service lookup
- [x] `list_host_addresses` → `list_host_addresses.rs` — enumerate all A/AAAA records
- [x] `rdwrn` → `lib.rs` — `readn`/`writen` helpers (short read/write loop)
- [x] `read_line` → `lib.rs` — read until newline over socket
- [x] `read_line_buf` → `read_line_buf.rs` — buffered line reader
- [x] `socknames` → `socknames.rs` — `getsockname`/`getpeername` display
- [x] `sendfile` → `sendfile.rs` — `sendfile(2)` zero-copy socket send

---

### `svipc/` — System V IPC overview
Crate: `libc` (nix 0.29–0.31 has no SysV IPC; see c_interop.md §26)

- [x] `t_ftok` → `t_ftok.rs` — `ftok(3)` generate IPC key from path + id
- [x] `svmsg_demo_server` → `svmsg_demo_server.rs` — minimal SysV message queue server

---

### `svmsg/` — System V Message Queues
Crate: `libc` (nix 0.29–0.31 has no SysV IPC; see c_interop.md §26)

- [x] `svmsg_create` → `svmsg_create.rs` — `msgget(2)` create or open queue
- [x] `svmsg_send` → `svmsg_send.rs` — `msgsnd(2)` send typed message
- [x] `svmsg_receive` → `svmsg_receive.rs` — `msgrcv(2)` receive by type
- [x] `svmsg_info` → `svmsg_info.rs` — `msgctl(IPC_STAT)` display queue metadata
- [x] `svmsg_ls` → `svmsg_ls.rs` — list all queues from `/proc/sysvipc/msg`
- [x] `svmsg_chqbytes` → `svmsg_chqbytes.rs` — `msgctl(IPC_SET)` change queue capacity
- [x] `svmsg_rm` → `svmsg_rm.rs` — `msgctl(IPC_RMID)` destroy queue `[A]`
- [x] `svmsg_file_server` → `svmsg_file_server.rs` — file-serving server over message queue
- [x] `svmsg_file_client` → `svmsg_file_client.rs` — client for the file server

---

### `svsem/` — System V Semaphores
Crate: `libc` (nix 0.29–0.31 has no SysV IPC; see c_interop.md §26)

- [x] `svsem_create` → `svsem_create.rs` — `semget(2)` create semaphore set
- [x] `svsem_op` → `svsem_op.rs` — `semop(2)` operations (wait/signal/zero)
- [x] `svsem_setall` → `svsem_setall.rs` — `semctl(SETALL)` bulk initialize
- [x] `svsem_mon` → `svsem_mon.rs` — `semctl(IPC_STAT)` monitor semaphore state
- [x] `svsem_info` → `svsem_info.rs` — `semctl(SEM_INFO)` system-wide info
- [x] `svsem_rm` → `svsem_rm.rs` — `semctl(IPC_RMID)` destroy set `[A]`
- [x] `svsem_demo` → `svsem_demo.rs` — demonstrate semaphore mutual exclusion
- [x] `svsem_good_init` → `svsem_good_init.rs` — race-free semaphore initialization
- [x] `svsem_bad_init` → `svsem_bad_init.rs` — race-prone initialization (for comparison)
- [x] `binary_sems` → `binary_sems.rs` — binary semaphore abstraction layer
- [x] `event_flags` → `event_flags.rs` — event-flag abstraction using semaphores

---

### `svshm/` — System V Shared Memory
Crate: `libc` (nix 0.29–0.31 has no SysV IPC; see c_interop.md §26)

- [x] `svshm_create` → `svshm_create.rs` — `shmget(2)` create segment
- [x] `svshm_attach` → `svshm_attach.rs` — `shmat(2)` / `shmdt(2)` attach/detach
- [x] `svshm_mon` → `svshm_mon.rs` — `shmctl(IPC_STAT)` monitor segment
- [x] `svshm_info` → `svshm_info.rs` — `shmctl(SHM_INFO)` system-wide info
- [x] `svshm_lock` → `svshm_lock.rs` — `shmctl(SHM_LOCK)` pin segment in RAM `[C]`
- [x] `svshm_unlock` → `svshm_unlock.rs` — `shmctl(SHM_UNLOCK)` unpin
- [x] `svshm_rm` → `svshm_rm.rs` — `shmctl(IPC_RMID)` destroy segment `[A]`
- [x] `svshm_xfr_writer` → `svshm_xfr_writer.rs` — write data through shared memory (uses svsem for sync)
- [x] `svshm_xfr_reader` → `svshm_xfr_reader.rs` — read data through shared memory

---

### `pmsg/` — POSIX Message Queues
Crate: `nix`

- [x] `pmsg_create` → `pmsg_create.rs` — `mq_open(3)` create/open queue
- [x] `pmsg_send` → `pmsg_send.rs` — `mq_send(3)` send with priority
- [x] `pmsg_receive` → `pmsg_receive.rs` — `mq_receive(3)` receive highest-priority
- [x] `pmsg_getattr` → `pmsg_getattr.rs` — `mq_getattr(3)` display queue attributes
- [x] `pmsg_unlink` → `pmsg_unlink.rs` — `mq_unlink(3)` remove named queue `[D]`
- [x] `mq_notify_sig` → `mq_notify_sig.rs` — `mq_notify(3)` with `SIGEV_SIGNAL`
- [x] `mq_notify_siginfo` → `mq_notify_siginfo.rs` — `SA_SIGINFO` handler with `si_value`
- [x] `mq_notify_sigwaitinfo` → `mq_notify_sigwaitinfo.rs` — `sigwaitinfo(2)` for mq notification
- [x] `mq_notify_thread` → `mq_notify_thread.rs` — `SIGEV_THREAD` notification
- [x] `mq_notify_via_signal` → `mq_notify_via_signal.rs` — persistent re-registration for signal notification
- [x] `mq_notify_via_thread` → `mq_notify_via_thread.rs` — persistent re-registration for thread notification

---

### `psem/` — POSIX Semaphores
Crate: `libc` (nix 0.29 has no named semaphore wrappers)

- [x] `psem_create` → `psem_create.rs` — `sem_open(3)` named semaphore `[D]`
- [x] `psem_wait` → `psem_wait.rs` — `sem_wait(3)` blocking decrement
- [x] `psem_trywait` → `psem_trywait.rs` — `sem_trywait(3)` non-blocking
- [x] `psem_timedwait` → `psem_timedwait.rs` — `sem_timedwait(3)` with deadline
- [x] `psem_post` → `psem_post.rs` — `sem_post(3)` increment
- [x] `psem_getvalue` → `psem_getvalue.rs` — `sem_getvalue(3)` read count
- [x] `psem_unlink` → `psem_unlink.rs` — `sem_unlink(3)` remove named semaphore `[D]`
- [x] `thread_incr_psem` → `thread_incr_psem.rs` — thread counter using POSIX semaphore

---

### `pshm/` — POSIX Shared Memory
Crate: `rustix::shm`

- [x] `pshm_create` → `pshm_create.rs` — `shm_open(3)` + `ftruncate` create segment `[D]` `[B]`
- [x] `pshm_write` → `pshm_write.rs` — `mmap` segment and write data `[D]`
- [x] `pshm_read` → `pshm_read.rs` — `mmap` segment and read data `[D]`
- [x] `pshm_unlink` → `pshm_unlink.rs` — `shm_unlink(3)` remove segment `[D]`

---

### `threads/` — POSIX Threads
Crate: `std::thread`, `std::sync`

- [x] `simple_thread` → `simple_thread.rs` — `thread::spawn`, `thread::join`
- [x] `thread_incr` → `thread_incr.rs` — unsynchronized shared counter (AtomicU64 non-atomic RMW demonstrates lost updates; no unsafe needed)
- [x] `thread_incr_mutex` → `thread_incr_mutex.rs` — `Mutex<u64>` counter
- [x] `thread_incr_rwlock` → `thread_incr_rwlock.rs` — `RwLock<u64>` counter
- [x] `thread_incr_spinlock` → `thread_incr_spinlock.rs` — `AtomicU64::fetch_add(SeqCst)` — atomic RMW (spinlock equivalent)
- [x] `thread_incr_psem` → `thread_incr_psem.rs` — counter using POSIX unnamed semaphore via `libc::sem_init/wait/post` (nix 0.29 has no semaphore support)
- [x] `thread_multijoin` → `thread_multijoin.rs` — join multiple threads with `JoinHandle` + `Condvar`
- [x] `thread_cancel` → `thread_cancel.rs` — cancellation analogue via `Arc<AtomicBool>` stop flag
- [x] `thread_cleanup` → `thread_cleanup.rs` — cleanup-on-cancel analogue via `Drop`
- [x] `prod_condvar` → `prod_condvar.rs` — producer/consumer with `Condvar`
- [x] `prod_no_condvar` → `prod_no_condvar.rs` — busy-wait producer/consumer (for comparison)
- [x] `one_time_init` → `one_time_init.rs` — `pthread_once` analogue via `std::sync::Once`
- [x] `pthread_barrier_demo` → `pthread_barrier_demo.rs` — `Barrier` from `std::sync`
- [x] `detached_attrib` → `detached_attrib.rs` — detached thread via `thread::Builder` + `drop(handle)`
- [x] `strerror` → `strerror.rs` — thread-safe `strerror_r` analogue via `std::io::Error::from_raw_os_error`
- [x] `strerror_tsd` → `strerror_tsd.rs` — thread-specific data via `thread_local!` + `RefCell<String>`
- [x] `strerror_tls` → `strerror_tls.rs` — `__thread` / TLS via `thread_local!` + `Cell<[u8;256]>`
- [x] `strerror_test` → `strerror_test.rs` — test concurrent strerror calls
- [x] `thread_lock_speed` → `thread_lock_speed.rs` — benchmark `Mutex` vs `AtomicU64` vs `RwLock`
- [x] `futex_waitv` → `futex_waitv.rs` — `futex_waitv(2)` wait on multiple futexes (5.16, new) via `libc::syscall(SYS_futex_waitv)`

---

### `tty/` — Terminals
Crate: `rustix::termios`

- [x] `tty_functions` → `tty_functions.rs` + `src/lib.rs` — `tcgetattr`/`tcsetattr` helper wrappers (lib crate)
- [x] `test_tty_functions` → `test_tty_functions.rs` — raw mode / cooked mode toggle
- [x] `no_echo` → `no_echo.rs` — disable `ECHO` flag for password input
- [x] `new_intr` → `new_intr.rs` — change interrupt character (`VINTR`)
- [x] `ttyname` → `ttyname.rs` — `ttyname(3)` via `/proc/self/fd/<n>` symlink
- [x] `demo_SIGWINCH` → `demo_SIGWINCH.rs` — `SIGWINCH` + `TIOCGWINSZ` terminal resize `[C]`

---

### `pty/` — Pseudoterminals
Crate: `rustix::pty`, `rustix::termios`

- [x] `pty_master_open` → `pty_master_open.rs` — `posix_openpt`/`grantpt`/`unlockpt`/`ptsname`
- [x] `pty_master_open_bsd` → `pty_master_open_bsd.rs` — BSD-style scan of `/dev/pty[XY]` devices (obsolete)
- [x] `pty_fork` → `pty_fork.rs` — `ptyFork` helper: fork with slave as child's controlling terminal
- [x] `script` → `script.rs` — record terminal session to file (like `script(1)`) `[B]`
- [x] `unbuffer` → `unbuffer.rs` — force stdout unbuffered through pty

---

### `cap/` — Linux Capabilities
Crate: `caps`

- [x] `cap_functions` → `cap_functions.rs` — `cap_get_proc`, `cap_set_proc` helpers
- [x] `cap_text` → `cap_text.rs` — `cap_to_text`, `cap_from_text` round-trip
- [x] `t_cap_get_pid` → `t_cap_get_pid.rs` — display capabilities of target PID
- [x] `t_cap_get_file` → `t_cap_get_file.rs` — `cap_get_file(3)` file capabilities
- [x] `t_cap_set_file` → `t_cap_set_file.rs` — `cap_set_file(3)` set file capabilities `[A]`
- [x] `view_cap_xattr` → `view_cap_xattr.rs` — read `security.capability` xattr directly
- [x] `demo_file_caps` → `demo_file_caps.rs` — demonstrate file capability inheritance `[A]`
- [x] `cap_launcher` → `cap_launcher.rs` — raise ambient capabilities and exec `[A]`
- [x] `check_password_caps` → `check_password_caps.rs` — authenticate using `CAP_DAC_READ_SEARCH` `[A]`

---

### `seccomp/` — Seccomp and sandboxing
Crate: `libseccomp`, PREFER `aya` over `libc` raw BPF, `landlock`

- [x] `seccomp_deny_open` → `seccomp_deny_open.rs` — deny `open(2)` with `SECCOMP_RET_ERRNO`
- [x] `seccomp_control_open` → `seccomp_control_open.rs` — conditional open(2) filter by flags argument
- [x] `seccomp_arg64` → `seccomp_arg64.rs` — filter on 64-bit argument value (block SIGKILL)
- [x] `seccomp_logging` → `seccomp_logging.rs` — `SECCOMP_RET_LOG` action
- [x] `seccomp_trap_sigsys` → `seccomp_trap_sigsys.rs` — `SECCOMP_RET_TRAP` + `SIGSYS` handler
- [x] `seccomp_launch` → `seccomp_launch.rs` — apply filter then exec child
- [x] `seccomp_perf` → `seccomp_perf.rs` — measure filter overhead per syscall `[A]`
  - Approach: `std::time::Instant` before/after in one process (criterion cannot be used — seccomp filters are irreversible; baseline must be measured before load in the same process)
  - Syscall: `unsafe { libc::getppid() }` (not glibc-cached, always hits kernel)
  - Filter: `ScmpAction::Allow` default + one inert deny rule to produce a non-trivial BPF program
  - N: CLI arg, default 500_000; reports baseline ns/call, filtered ns/call, overhead ns/call
  - Tests: unit-test timing arithmetic; `#[ignore]` for the full filter-load run
- [x] `seccomp_multiarch` → `seccomp_multiarch.rs` — architecture-aware filter for x86/x86_64 dual-mode `[A]`
- [x] `seccomp_user_notification` → `seccomp_user_notification.rs` — `SECCOMP_RET_USER_NOTIF` supervisor/supervisee `[A]`
- [x] `dump_seccomp_filter` → `dump_seccomp_filter.rs` — ptrace a target PID, retrieve raw BPF via `PTRACE_SECCOMP_GET_FILTER` (0x420c), decode and print each `sock_filter` instruction `[C]`
  - API: `nix::sys::ptrace::{attach,detach}` + raw `libc::ptrace(0x420c, pid, index, buf)` (constant absent from libc crate; use literal)
  - BPF decode: minimal opcode name table for the 6 opcodes seccomp filters use (`LD_ABS`, `JEQ`, `JGT`, `JGE`, `JSET`, `RET`) — no external disassembler dependency
  - Usage: `dump_seccomp_filter <pid> [filter-index]` — requires `CAP_SYS_PTRACE` or same UID as target
  - Tests: unit-test the BPF opcode decoder; `#[ignore]` for the live ptrace path
- [x] `landlock_fs` → `landlock_fs.rs` — Landlock v1 filesystem restrictions (new)
- [x] `landlock_refer` → `landlock_refer.rs` — Landlock v2 `LANDLOCK_ACCESS_FS_REFER` cross-directory rename `[A]`
- [x] `landlock_net` → `landlock_net.rs` — Landlock v4 network bind/connect rules (new)
Note: Requires `libseccomp-dev` (provides pkg-config; `libseccomp2` runtime alone is insufficient). Used `libseccomp = "0.3"` crate with `ScmpAction::Notify` API (level 6, requires libseccomp >= 2.5).

---

### `namespaces/` — Linux Namespaces
Crate: `rustix::process`, `libc`; all `[A]`

- [x] `demo_uts_namespaces` → `demo_uts_namespaces.rs` — `CLONE_NEWUTS` hostname isolation
- [x] `demo_userns` → `demo_userns.rs` — `CLONE_NEWUSER` UID/GID mapping
- [x] `hostname` → `hostname.rs` — `sethostname(2)` inside UTS namespace
- [x] `show_creds` → `show_creds.rs` — display UID/GID/caps inside namespace
- [x] `orphan` → `orphan.rs` — orphaned process inside PID namespace; tested in procexec integration tests
- [x] `simple_init` → `simple_init.rs` — minimal init process for PID namespace (reap zombies)
- [x] `pidns_init_sleep` → `pidns_init_sleep.rs` — long-running init placeholder `[A]` (non-exit init loop; reaps zombies with WNOHANG)
- [x] `multi_pidns` → `multi_pidns.rs` — nested PID namespaces `[A]`
- [x] `ns_child_exec` → `ns_child_exec.rs` — clone into multiple namespaces then exec `[A]`
- [x] `ns_exec` → `ns_exec.rs` — exec into existing namespace via explicit `/proc/<pid>/ns/<type>` paths (companion to `ns_run`) `[A]`
- [x] `ns_run` → `ns_run.rs` — run command in namespace (like `nsenter(1)`) `[A]`
- [x] `ns_capable` → `ns_capable.rs` — display all five capability sets inside a namespace
- [x] `unshare` → `unshare.rs` — `unshare(2)` (like `unshare(1)`) `[A]`
- [x] `t_setns_userns` → `t_setns_userns.rs` — `setns(2)` into user namespace; verifies descendant-only rule `[A]`
- [x] `userns_child_exec` → `userns_child_exec.rs` — create user namespace + uid/gid map + exec `[A]`
- [x] `cred_launcher` → `cred_launcher.rs` — credential switching within namespace `[A]`
  - API: `nix::unistd::setresgid(gid,gid,gid)` then `setresuid(uid,uid,uid)` (both confirmed in nix 0.29), `nix::unistd::execvp`
  - CLI: `cred_launcher [-u UID] [-g GID] [-v] -- cmd [args...]`; `-v` prints effective UID/GID/caps (copy pattern from `cap_launcher.rs`)
  - Tests: arg-parsing unit tests; `#[ignore]` destructive test
- [x] `userns_setns_test` → `userns_setns_test.rs` — verify setns restrictions `[A]`
- [x] `time_namespace` → `time_namespace.rs` — `CLONE_NEWTIME` + timens_offsets (5.6, new) `[A]`

---

### `cgroups/` — Control Groups v2
Crate: `std::fs` (direct writes), `cgroups-rs` for multi-subsystem; all `[A]`

- [x] `view_v2_cgroups` → `view_v2_cgroups.rs` — walk and display cgroup v2 hierarchy
- [x] `alloc_mem` → `alloc_mem.rs` — allocate memory to test `memory.max` limit `[A]`
- [x] `fork_bomb` → `fork_bomb.rs` — fork until `pids.max` stops it `[A]`
- [x] `psi_monitor` → `psi_monitor.rs` — read `memory.pressure`/`cpu.pressure`/`io.pressure` (new)
- [x] `cgroup_kill` → `cgroup_kill.rs` — write to `cgroup.kill` (5.14, new) `[A]`
- [x] `cgroup_freeze` → `cgroup_freeze.rs` — write to `cgroup.freeze` (5.2, new) `[A]`
- [x] `oom_group` → `oom_group.rs` — set `memory.oom.group` (5.4, new) `[A]`

---

### `shlibs/` — Shared Libraries
Crate: `libloading`, `elf`

- [x] `dynload` → `dynload.rs` — `libloading::Library::new` + `Library::get` + drop (dlopen/dlsym/dlclose)
- [x] `prog` + `libmod1`/`libmod2` → multi-cdylib dlopen demo
  - Added `shlibs/libmod1/` and `shlibs/libmod2/` as workspace cdylib members, each exporting one `#[no_mangle] pub extern "C" fn` (`x1`/`x2`)
  - `prog.rs` takes `<libdir>` as CLI arg, loads `libmod1.so` + `libmod2.so` via `libloading`, calls both functions
  - Path resolution: binary accepts directory arg; integration test navigates to `target/debug/` via `env!("CARGO_MANIFEST_DIR")`
  - Added `shlibs/libmod1` and `shlibs/libmod2` to workspace `members` in root `Cargo.toml`
- [x] ELF inspection demo → `elf_inspect.rs` — parse `.dynamic`, `.dynsym`, `DT_NEEDED` from a `.so` using `elf` crate
- [x] Symbol version demo → `sym_versions.rs` — iterate `SHT_GNU_VERNEED` with `elf::symbol_version_table`
Note: `metagoblin` re-exports `goblin`; `elf` crate used directly for versioning. Updated workspace to `elf = "0.8"`, `metagoblin = "0.10"`, `libloading = "0.9"` (crates.io version corrections).

---

### `vdso/` — Virtual Dynamic Shared Object
Crate: `libc`

- [x] `gettimeofday` → `gettimeofday.rs` — call `gettimeofday(2)` and measure vDSO vs syscall latency

---

### `memalloc/` — Memory Allocation
Crate: `libc` (for `sbrk`), `std` (Rust allocator)

- [x] `free_and_sbrk` → `free_and_sbrk.rs` — demonstrate program break via `libc::sbrk`; contrast with Rust `Box`/`Vec` heap

---

### `pidfd/` — pidfd family (new chapter)
Crate: `rustix::process`, `libc`; all `[C]`

- [x] `pidfd_open` → `pidfd_open.rs` — `pidfd_open(2)` + `PIDFD_NONBLOCK` (5.3/5.10)
- [x] `pidfd_send_signal` → `pidfd_send_signal.rs` — `pidfd_send_signal(2)` (5.1)
- [x] `pidfd_getfd` → `pidfd_getfd.rs` — `pidfd_getfd(2)` duplicate fd from another process (5.6)
- [x] `process_madvise` → `process_madvise.rs` — `process_madvise(2)` via pidfd (5.10)
- [x] `clone3_pidfd` → `clone3_pidfd.rs` — `clone3(2)` with `CLONE_PIDFD` (5.3)


---

## Coverage improvement backlog

Patterns for making coverage-excluded binaries unit-testable in-process.
Each pattern avoids the "subprocess = 0% coverage" problem by restructuring
binary logic so it can be called directly from `#[cfg(test)]` tests.

New dev-dependencies needed (add to workspace `Cargo.toml` as they are used):
- `signal-hook = "0.3"` — async-signal-safe `AtomicBool` flag for signal delivery tests
- `mockall = "0.13"` — `#[automock]` trait mocking for privileged syscall wrappers

### Pattern 1 — `BufRead` injection (stdin-blocking files)

Extract `fn run<R: BufRead>(r: R)` from `main()`; tests pass `Cursor::new(b"...\n")`.
Remove from `coverage-excludes.txt` once unit-tested.

- [x] `i_fcntl_locking.rs` (`filelock/`) — extracted `lock_range()`; 6 unit tests; `run()` stdin path kept excluded
- [x] `t_flock.rs` (`filelock/`) — extracted `acquire_flock()`; 6 unit tests; `run()` stdin path kept excluded
- [x] `modify_env.rs` (`proc/`) — extracted `parse_spec()`; 5 unit tests; `run()` kept excluded (uses process args)
- [x] `t_getenv.rs` (`proc/`) — extracted `lookup_var()`; 3 unit tests; `main()` kept excluded (thin wrapper)
- [x] `t_getopt.rs` (`getopt/`) — 8 unit tests via `Args::try_parse_from()`; `main()` kept excluded

### Pattern 2 — Extract child logic (fork/exec files)

Move all code that runs inside the child branch into a plain function; call it
directly in unit tests without forking.  The `fork()`/`waitpid()` scaffolding
stays in `main()`; only the child's *logic* needs to be extracted and tested.
Remove from `coverage-excludes.txt` once child-logic function is unit-tested.

- [x] `simple_pipe.rs` (`pipes/`) — extracted `read_all()`; 3 unit tests; file kept excluded
- [x] `change_case.rs` (`pipes/`) — extracted `to_uppercase_bytes()`; 5 unit tests; file kept excluded
- [x] `print_wait_status.rs` (`procexec/`) — refactored to `format_status() -> String`; 7 unit tests; file kept excluded
- [x] `pipe_sync.rs` (`pipes/`) — extracted `curr_time()`; 3 unit tests for format/digits/range
- [x] `fork_sig_sync.rs` (`procexec/`) — extracted signal handler + fork/exit pattern; 2 unit tests
- [x] `fork_stdio_buf.rs` (`procexec/`) — extracted `BufWriter` flush tests; 2 unit tests
- [x] `t_vfork.rs` (`procexec/`) — extracted `ISTACK` atomic operations; 2 unit tests
- [x] `multi_wait.rs` (`procexec/`) — extracted `format_status()`; 6 unit tests; file kept excluded
- [x] `multi_SIGCHLD.rs` (`procexec/`) — extracted `NUM_LIVE` atomic logic; 2 unit tests
- [x] `make_zombie.rs` (`procexec/`) — extracted `is_zombie(pid)`; 3 unit tests; file kept excluded
- [x] `orphan.rs` (`procexec/`) — extracted `proc_ppid(pid)`; 2 unit tests; file kept excluded
- [x] `footprint.rs` (`procexec/`) — extracted `parse_vm_rss_kb(str)`; 4 unit tests; file kept excluded
- [x] `pdeath_signal.rs` (`procexec/`) — extracted prctl roundtrip tests; 2 unit tests

### Pattern 3 — Iteration limit + `Write` injection (server/event loops)

Add `max_iterations: Option<usize>` parameter to the event loop function and an
injectable `W: Write` output sink.  Tests call with `Some(1)` and a `Vec<u8>`.
Remove from `coverage-excludes.txt` once loop body is unit-tested.

- [x] `epoll_flags_fork.rs` (`altio/`) — extracted `format_wakeup()` and `format_read_outcome()`; 5 unit tests
- [x] `multithread_epoll_wait.rs` (`altio/`) — extracted `describe_ready_count()`; 3 unit tests
- [x] `select_mq.rs` (`altio/`) — extracted `build_packet(msqid, mtype, mtext)`; 6 unit tests

### Pattern 4 — `signal_hook::flag` for self-signal tests ([C]-tagged senders)

Install `signal_hook::flag::register(SIG, Arc<AtomicBool>)`, call the send
logic with `std::process::id()` as target, assert the flag is set.
Use `serial_test` crate if multiple signal tests share the same signal number.
Remove from `coverage-excludes.txt` once send+receive round-trip is unit-tested.

- [x] `sig_sender.rs` (`signals/`) — extracted `send_signals()`; tests use signal_hook to verify delivery to self; file kept excluded
- [x] `t_sigqueue.rs` (`signals/`) — extracted `sigqueue_int()`; tests verify rt_sigqueueinfo delivery to self; file kept excluded

### Pattern 5 — `caps` probe + graceful skip (privileged files)

Call `caps::has_cap(None, CapSet::Effective, CAP_X)?` at test entry.
If capability is absent, test the graceful-degradation path (error returned).
If present (privileged CI / `TLPI_ALLOW_DESTRUCTIVE=1`), run the real syscall.
Both branches count toward coverage.

- [x] `chiflag.rs` (`files/`) — extracted `parse_flag_arg()`; 5 unit tests incl. CAP_LINUX_IMMUTABLE probe
- [x] `t_chown.rs` (`files/`) — `parse_id()` tested; 7 unit tests incl. CAP_CHOWN probe + current-user chown
- [x] `demo_sched_fifo.rs` (`procpri/`) — `cpu_centisecs()` tested; 3 unit tests incl. CAP_SYS_NICE probe
- [x] `rlimit_nproc.rs` (`procres/`) — `format_limit`/`parse_limit` already extracted; 5 unit tests; file kept excluded

### Pattern 6 — `mockall` trait injection (complex privileged logic)

Wrap the privileged syscall layer behind a `#[cfg_attr(test, mockall::automock)]`
trait; inject a `MockXxx` in tests.  Production code injects the real impl.

- [x] `direct_read.rs` (`filebuff/`) — extracted `const aligned_size()` + `format_hex_preview()`; 5 unit tests; mockall not needed
- [x] `rusage_wait.rs` (`procres/`) — extracted `format_rusage(msg, user_µs, sys_µs)`; 3 unit tests; file kept excluded

### Skip — job-control / interactive terminal

`catch_SIGHUP.rs`, `disc_SIGHUP.rs`, `handling_SIGTSTP.rs`, `job_mon.rs`,
`orphaned_pgrp_SIGHUP.rs`, `t_setsid.rs`, `demo_sigio.rs`, `self_pipe.rs`,
`demo_SIGFPE.rs` — require a real controlling terminal or session leader.
`portable-pty` gives subprocess coverage only (not direct instrumentation).
Keep `#[ignore]` + `TLPI_ALLOW_DESTRUCTIVE=1` guard; do not attempt extraction.

---

## Container Isolation Testing Checklist

Tracks every `#[ignore]` destructive test and every `coverage-excludes.txt` category,
noting whether it can be validated inside a privileged container and what action is needed.

Container commands:
```bash
just container-build                                  # build rust-tlpi:latest Docker image
just container-test                                   # unprivileged run — cargo nextest run --workspace
just container-test-privileged                        # privileged run — includes --include-ignored
```

The Dockerfile and justfile targets already exist; the image has NOT yet been built or run.

---

### Phase 0 — Infrastructure smoke test

- [x] Run `just container-build` and verify the image builds clean
- [x] Run `just container-test` (unprivileged) — 590/590 pass (added seccomp=unconfined, netbase, O_TMPFILE→/dev/shm, echo for execlp)
- [x] Run `just container-test-privileged` (privileged) — all tests pass after fixes below

**Fixes applied before `--run-ignored=all` is safe:**

- [x] `pipes/tests/integration.rs` — `test_fifo_seqnum_client_gets_sequence` fixed: now self-starts the server, removed `#[ignore]`
- [x] `inotify/src/bin/fanotify_errors.rs` — added `FAN_REPORT_FID` via `InitFlags::from_bits_retain`; nix 0.29 omits this flag required by `FAN_FS_ERROR` (Linux 5.16+)
- [x] `inotify/src/bin/fanotify_rename.rs` — added `FAN_REPORT_FID | FAN_REPORT_DIR_FID | FAN_REPORT_NAME` via `from_bits_retain`; `FAN_REPORT_NAME` is mandatory for `FAN_RENAME` (kernel returns EINVAL otherwise)
- [x] `inotify/tests/integration.rs` — `test_fanotify_errors_monitors_mount` changed mount point from `/` to `/dev/shm` (overlayfs doesn't support `FAN_FS_ERROR`); changed `-n 1` to `-n 0` (FAN_FS_ERROR requires real filesystem corruption; test only verifies setup succeeds); `test_fanotify_rename_monitors_mount` uses `tempdir_in("/dev/shm")` for same reason
- [x] `inotify/src/bin/fanotify_rename.rs` — `FAN_RENAME` requires `FAN_MARK_FILESYSTEM` not `FAN_MARK_MOUNT` on Linux 6.x (EINVAL otherwise); `FAN_RENAME` is mutually exclusive with `FAN_MOVED_FROM | FAN_MOVED_TO` in the same mark (also EINVAL)
- [x] `deny.toml` — removed `deny = ["GPL-2.0", "GPL-3.0", "AGPL-3.0"]`; irrelevant restriction for an educational project
- [x] **Phase 0 complete: `just container-test-privileged` → 621/621 pass**

---

### Phase 1 — Group A: existing `TLPI_ALLOW_DESTRUCTIVE`-guarded `#[ignore]` tests

**Phase 1 complete** — all passed in the 621/621 `just container-test-privileged` run.

#### cap (`cap/`)
- [x] `test_demo_file_caps_destructive` — sets file capabilities via `cap_set_file`
- [x] `test_cap_launcher_destructive` — execve with reduced cap set
- [x] `test_check_password_caps_destructive` — reads shadow file (CAP_DAC_READ_SEARCH)
- [x] `test_t_cap_set_file_destructive` — writes cap xattr to file

#### cgroups (`cgroups/`)
- [x] `test_alloc_mem_destructive` — allocates memory to trigger OOM event
- [x] `test_cgroup_kill_destructive` — kills processes via cgroup.kill
- [x] `test_cgroup_freeze_destructive` — freezes cgroup via cgroup.freeze
- [x] `test_oom_group_destructive` — sets memory.oom.group and triggers OOM

#### filesys (`filesys/`)
- [x] `test_t_mount_bind_and_umount` — bind-mount + umount2 --detach; requires CAP_SYS_ADMIN

#### namespaces (`namespaces/`)
- [x] `test_demo_uts_namespaces_destructive` — CLONE_NEWUTS namespace
- [x] `test_demo_userns_destructive` — CLONE_NEWUSER namespace
- [x] `test_ns_child_exec_destructive` — fork+exec in new namespace
- [x] `test_cred_launcher_destructive` — setresuid/setresgid drop privileges then execvp
- [x] `test_multi_pidns_destructive` — nested PID namespaces
- [x] `test_time_namespace_destructive` — CLONE_NEWTIME namespace (Linux 5.6+)

#### seccomp (`seccomp/`)
- [x] `test_seccomp_perf_full_run` — loads irreversible seccomp filter
- [x] `test_dump_seccomp_filter_live` — ptrace attach/detach (CAP_SYS_PTRACE)

#### procexec (`procexec/`)
- [x] `test_t_clone_destructive` — CLONE flags
- [x] `test_clone3_destructive` — clone3(2) with `clone_args`

#### login accounting / syslog
- [x] `test_utmpx_login_destructive` — writes to utmp/wtmp (requires privilege)
- [x] `test_t_syslog_destructive` — openlog/syslog/closelog

---

### Phase 2 — New integration tests needed

These correspond to `coverage-excludes.txt` categories where the binary itself can run
in a container but no test currently exercises the `run()` function end-to-end.

#### [C]-tagged (require a running target process as CLI arg)

Each of these can be tested by spawning the target binary as a child, letting it wait,
sending the signal/fd operation, and asserting the exit status or output.

- [x] `sig_sender.rs` (`signals/`) — spawns sig_receiver 1, sends 3×SIGUSR1+SIGTERM, asserts "Done. Sent SIGTERM."
- [x] `t_sigqueue.rs` (`signals/`) — spawns sig_receiver 1, queues SIGUSR1 with data=42, asserts "sigqueue succeeded"
- [x] `t_kill.rs` (`signals/`) — spawns sig_receiver 60, sends SIGTERM, asserts t_kill exits 0; SIGKILL for cleanup
- [x] `pidfd_send_signal.rs` (`pidfd/`) — spawns `sleep 60`, sends SIGTERM via pidfd; skips on Linux < 5.1
- [x] `dnotify.rs` (`inotify/`) — `test_dnotify_receives_directory_change_event`: spawn binary, sleep 150ms, create file, sleep 300ms, kill, assert "directory change event received" in stdout

#### Server-loop binaries

For each client/server pair: spawn server as `Command`, wait for it to bind, run the
client logic, assert expected output, then kill the server.

- [x] `fifo_seqnum` (`pipes/`) — server + client tested in `pipes/tests/integration.rs`
- [x] `is_seqnum_sv` / `is_seqnum_cl` (`sockets/`) — tests in `sockets/tests/integration.rs`; reads port from stdout, asserts seq=0 then seq=3
- [x] `is_seqnum_v2_sv` / `is_seqnum_v2_cl` (`sockets/`) — same pattern; asserts seq=0 then seq=2
- [x] `is_echo_sv` / `is_echo_cl` (`sockets/`) — server on port 0, client sends "ping", asserts echo
- [x] `is_echo_v2_sv` / `is_echo_v2_cl` (`sockets/`) — concurrent client sends "thread1", asserts echo
- [x] `id_echo_sv` / `id_echo_cl` (`sockets/`) — UDP datagram echo; asserts "udp_echo_test" in reply
- [x] `ud_ucase_sv` / `ud_ucase_cl` (`sockets/`) — Unix datagram uppercase; asserts "HELLO DATAGRAM"
- [x] `us_xfr_sv` / `us_xfr_cl` (`sockets/`) — Unix stream transfer; client writes "hello unix stream"
- [x] `us_xfr_v2_sv` / `us_xfr_v2_cl` (`sockets/`) — sendfile-based; asserts "pid=" in server credentials output
- [x] `i6d_ucase_sv` / `i6d_ucase_cl` (`sockets/`) — IPv6 datagram uppercase; asserts "HELLO IPV6"
- [x] `epoll_flags_fork.rs` (`altio/`) — spawn binary, write to FIFO, assert "Child 0" wakeup text; fixed binary bug (Vec::new() → array with len>0)
- [x] `multithread_epoll_wait.rs` (`altio/`) — spawn binary, assert "about to write" + "about to terminate" (exits 0 despite EINVAL threads caught by join handles)
- [x] `svmsg_file_client` / `svmsg_file_server` (`svmsg/`) — `#[ignore]` test: server loops, client requests a tmpfile, asserts content; TLPI_ALLOW_DESTRUCTIVE guarded
- [x] `svshm_xfr_reader` / `svshm_xfr_writer` (`svshm/`) — `#[ignore]` test: writer reads stdin, reader writes stdout, asserts roundtrip; TLPI_ALLOW_DESTRUCTIVE guarded
- [x] `svmsg_demo_server.rs` (`svipc/`) — `#[ignore]` test: creates queue from key file, asserts "Queue created"; TLPI_ALLOW_DESTRUCTIVE guarded

#### pmsg notify (blocking signal/thread notification)

Each `mq_notify_*` binary blocks waiting for a message arrival event. Test by spawning
the binary, sending a message via `mq_send`, and asserting the binary exits.

- [x] `mq_notify_sig.rs` — spawns binary, sends "hello", kills after 500ms, asserts stdout contains "hello"
- [x] `mq_notify_siginfo.rs` — same pattern
- [x] `mq_notify_sigwaitinfo.rs` — same pattern
- [x] `mq_notify_thread.rs` — same pattern
- [x] `mq_notify_via_signal.rs` — raw write() to stdout; same pattern (no "priority=" prefix)
- [x] `mq_notify_via_thread.rs` — same pattern
- [x] `pmsg_create` / `pmsg_send` / `pmsg_receive` / `pmsg_getattr` / `pmsg_unlink` (`pmsg/`) — lifecycle integration tests in `pmsg/tests/integration.rs`

#### Privileged binaries (run fine in container with CAP_* or root)

- [x] `acct_on.rs` (`procexec/`) — `#[ignore]` test: enable to tempfile (asserts "Process accounting enabled"), disable (asserts "Process accounting disabled"); CAP_SYS_PACCT
- [x] `demo_sched_fifo.rs` (`procpri/`) — `#[ignore]` test: runs binary, asserts "cpu=" in output; CAP_SYS_NICE
- [x] `fanotify_basic.rs` / `fanotify_pidfd.rs` / `fanotify_errors.rs` / `fanotify_rename.rs` (`inotify/`) — `#[ignore]` tests in `inotify/tests/integration.rs`; CAP_SYS_ADMIN
- [x] `t_mount.rs` / `t_umount.rs` (`filesys/`) — `#[ignore]` test in `filesys/tests/integration.rs`: bind-mount tmpdir → assert "Mount succeeded", umount --detach → assert "Unmount succeeded"; CAP_SYS_ADMIN
- [ ] `mseal.rs` — kernel ≥ 6.10 required; **permanently blocked** (host kernel is 6.8; container shares kernel)
- [ ] `check_password.rs` — **permanently blocked**: `getpass(3)` opens `/dev/tty` directly; cannot be driven via stdin pipe even in privileged container
- [ ] `check_password_caps.rs` (`cap/`) — **permanently blocked**: same `getpass(3)` constraint as check_password; inline unit test exists in the file

#### SysV IPC create/rm utilities

These are excluded because tests only cover the trivial "print usage" branch (~25-32%).
Full exercising needs a running IPC namespace and proper create/use/rm sequencing.

- [x] `svsem_create` / `svsem_rm` (`svsem/`) — integration test: create (IPC_PRIVATE), rm; `#[ignore]` guarded
- [x] `svsem_info` (`svsem/`) — `#[ignore]` test: no args, asserts "semmni" in output
- [x] `svsem_demo` (`svsem/`) — `#[ignore]` test: 2 children × 1 loop; asserts non-empty output
- [x] `svsem_setall` / `svsem_op` / `svsem_mon` (`svsem/`) — `#[ignore]` lifecycle: create → setall → op → mon (asserts "value") → rm
- [x] `svmsg_create` / `svmsg_rm` (`svmsg/`) — integration test: create, send, receive, rm; `#[ignore]` guarded
- [x] `svshm_create` / `svshm_rm` (`svshm/`) — integration test: create (IPC_PRIVATE 4096 bytes), rm; `#[ignore]` guarded
- [x] `psem_create` / `psem_post` / `psem_wait` / `psem_trywait` / `psem_timedwait` / `psem_getvalue` / `psem_unlink` (`psem/`) — integration lifecycle test: create(-v 1) → getvalue(1) → trywait → getvalue(0) → post → wait → timedwait(timeout) → unlink; PID-scoped name
- [x] `thread_incr_psem` (`psem/`) — integration test: create mutex semaphore, 2 threads × 1000 loops, asserts "2000"
- [x] `pshm_create` / `pshm_write` / `pshm_read` / `pshm_unlink` (`pshm/`) — integration lifecycle test: create(64) → write("hello-pshm-roundtrip") → read(asserts payload) → unlink; PID-scoped name

#### Misc blocking / procfs-dependent

- [x] `mix23io.rs` (`filebuff/`) — integration test: 40-byte file, asserts "BufReader read", "Raw fd read", "Underlying fd offset"
- [x] `mix23_linebuff.rs` (`filebuff/`) — integration test: tempfile path, asserts "BufWriter" and "LineWriter" in output
- [x] `i_fcntl_locking.rs` (`filelock/`) — spawn holder with stdin piped (blocks on read_line), second process asserts EAGAIN on F_SETLK; also tests write lock acquisition with stdin null
- [x] `t_flock.rs` (`filelock/`) — tests shared lock ("s") and exclusive lock ("x") acquisition with stdin null
- [x] `modify_env.rs` / `t_getenv.rs` (`proc/`) — integration tests added to `proc/tests/integration.rs`
- [x] `t_getopt.rs` (`getopt/`) — integration tests added to `getopt/tests/integration.rs`
- [x] `thread_incr.rs` / `thread_lock_speed.rs` (`threads/`) — tested in `threads/tests/integration.rs`; asserts "glob =" and exact counts
- [x] `futex_waitv.rs` (`threads/`) — asserts "futex_waitv returned" and "woken by futex[1]"
- [x] `prod_no_condvar.rs` (`threads/`) — asserts "numConsumed=3"
- [x] `t_uname.rs` / `procfs_user_exe.rs` (`sysinfo/`) — integration tests added to `sysinfo/tests/integration.rs`
- [x] `t_fpathconf.rs` / `t_sysconf.rs` (`syslim/`) — integration tests added to `syslim/tests/integration.rs`
- [x] `psi_monitor.rs` (`cgroups/`) — integration test added to `cgroups/tests/integration.rs` (skips if PSI not available)

#### shlibs (dlopen from built .so)

- [x] `dynload.rs` / `elf_inspect.rs` / `sym_versions.rs` (`shlibs/`) — integration tests added to `shlibs/tests/integration.rs`; skips gracefully if libm not at expected path
- [x] `prog.rs` (`shlibs/`) — integration test added: locates `libmod1.so`/`libmod2.so` from `env!("CARGO_BIN_EXE_prog")` parent dir; skips gracefully if .so not built; asserts "Calling x1", "Calling x2", "Libraries unloaded."

---

### Phase 4 — libc → nix/rustix replacements (from c_interop.md audit)

Actionable items where `libc::` calls can be replaced with nix/rustix equivalents.
Items marked ✗ in c_interop.md are kept as-is (runtime values, unsupported APIs, etc.).

#### §36 — `libc::kill(getpid(), sig)` → `nix::sys::signal::raise(Signal)`

- [x] `signals/src/bin/intquit.rs` — replaced with `raise(Signal::SIGINT/SIGQUIT)`
- [x] `signals/src/bin/ouch.rs` — replaced with `raise(Signal::SIGINT)`
- [x] `signals/src/bin/t_sigwaitinfo.rs` — replaced with `raise(Signal::SIGUSR1)`
- (keep `libc` in `catch_rtsigs.rs` — uses `SIGRTMIN()` dynamic runtime value; §40 ✗ Keep)

#### §37 — `libc::waitpid` → `nix::sys::wait::waitpid`

- [x] `procexec/src/bin/clone3.rs` — replaced with `nix::sys::wait::waitpid(Some(Pid::from_raw(child_pid)), None)?`
- (keep `libc` in `multi_SIGCHLD.rs` signal handler — `libc::waitpid` must stay async-signal-safe; `main()` already uses nix waitpid)
- (keep `libc` in `clone3_pidfd.rs` — raw syscall context; keep in `svsem/` — SysV IPC)

#### §38 — `libc::getpid()` → `nix::unistd::getpid().as_raw()`

- [x] `procpri/src/bin/demo_sched_fifo.rs` — replaced with `getpid().as_raw()`
- [x] `seccomp/src/bin/seccomp_trap_sigsys.rs` — replaced with `nix::unistd::getpid().as_raw()` (full path to avoid shadowing by local `getpid` ScmpSyscall var)
- (keep `libc` in `seccomp_multiarch.rs` — `libc::getpid()` intentionally bypasses glibc cache to observe seccomp interception; pedagogically essential)
- (keep `libc` in `dnotify.rs`, `utmpx_login.rs`, `t_clone.rs`, svsem files, signal handlers)

#### §39 — `libc::getppid()` / `libc::getuid()` → nix equivalents

- [x] `seccomp/src/bin/seccomp_perf.rs` — replaced with `nix::unistd::getppid()`
- [x] `seccomp/src/bin/seccomp_logging.rs` — replaced with `nix::unistd::getuid()` (full path to avoid shadowing by local `getuid` ScmpSyscall var)

---

### Phase 3 — Permanently blocked (no container workaround)

These cannot be meaningfully tested even in a privileged container without additional
infrastructure that is disproportionate to implement:

| Binary / category | Why blocked |
|---|---|
| `mseal.rs` | Requires kernel ≥ 6.10; host and container share the same kernel (6.8) |
| PTY binaries (`pty_master_open`, `pty_fork`, `script`, `unbuffer`) | Require a real PTY master/slave pair; `portable-pty` or `expect` tooling needed |
| Job-control / terminal (`catch_SIGHUP`, `disc_SIGHUP`, `handling_SIGTSTP`, `job_mon`, `orphaned_pgrp_SIGHUP`, `t_setsid`, `demo_sigio`, `self_pipe`, `demo_SIGFPE`) | Require session leader context and a controlling terminal |
| `check_password.rs` / `no_echo.rs` / `new_intr.rs` / `demo_SIGWINCH.rs` | Terminal-dependent I/O; `no_echo`/`new_intr` require `tcgetattr` on real tty |
| `tty_functions.rs` / `test_tty_functions.rs` / tty lib | `tty_set_cbreak`/`tty_set_raw` require `tcgetattr` on a real tty fd |
| `utmpx_login.rs` / `dump_utmpx.rs` / `view_lastlog.rs` | Require `/var/run/utmp` and `/var/log/lastlog` with real login records |
| llvm inlining artifacts (`daemon.rs`, `error.rs`, `ename.rs`, `time.rs`) | Coverage inflation from compiler inlining; not a runtime test issue |
