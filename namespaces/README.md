# namespaces — Linux Namespaces (TLPI §44 supplement)

Linux namespaces partition global kernel resources so that each namespace has its own independent view of that resource.  Processes within a namespace see only the namespace-local state; changes are invisible to processes in other namespaces.  The eight namespace types are:

| Type | `CLONE_NEW*` flag | Isolated resource | Kernel version |
|------|-------------------|-------------------|----------------|
| Mount | `CLONE_NEWNS` | Filesystem mount table | 2.4.19 |
| UTS | `CLONE_NEWUTS` | Hostname + NIS domain name | 2.6.19 |
| IPC | `CLONE_NEWIPC` | SysV IPC objects, POSIX message queues | 2.6.19 |
| PID | `CLONE_NEWPID` | PID numbering — new namespace has its own PID 1 | 3.8 |
| Network | `CLONE_NEWNET` | Network stack, interfaces, routing tables, ports | 2.6.24 |
| User | `CLONE_NEWUSER` | UID/GID mappings — unprivileged namespace creation | 3.8 |
| Cgroup | `CLONE_NEWCGROUP` | cgroup root directory | 4.6 |
| Time | `CLONE_NEWTIME` | `CLOCK_MONOTONIC`/`CLOCK_BOOTTIME` offsets | 5.6 |

Namespaces are created with `clone(2)` (at fork time), `unshare(2)` (in the calling process, no fork), or joined later with `setns(2)`.  Existing namespaces are referenced via `/proc/PID/ns/<type>` symlinks; holding an open file descriptor to one of these files keeps the namespace alive even after all processes inside it exit.

TLPI reference: Chapter 44 (Linux namespaces supplement).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI homepage: https://man7.org/tlpi/

---

## Crate usage summary

| Crate | Used for |
|-------|----------|
| `rustix` | `getuid`/`getgid`/`geteuid`/`getegid`, `getpid`, `uname` (hostname read), `thread::unshare_unsafe` |
| `nix` | `fork`, `waitpid`, `execvp`, `pipe`, `read`/`write` on pipe fds, `sethostname`, `getgroups`, `setresuid`/`setresgid`, `signal::kill`, `pause` |
| `libc` | `unshare(2)` with `CLONE_NEW*` flags, `setns(2)`, `clock_gettime(CLOCK_BOOTTIME)` |
| `caps` | capability set inspection (`CapSet::Permitted/Effective/Bounding/Ambient/Inheritable`) |
| `anyhow` | error propagation in all binary `main()` functions |

`rustix::thread::unshare_unsafe` is used when a typed `UnshareFlags` wrapper exists (`NEWPID`, `NEWTIME`).  For the full suite of six `CLONE_NEW*` flags required by multi-namespace tools, `libc::unshare` is called directly because the `rustix` wrapper does not yet expose every flag combination in a stable API.

---

## Binaries

### `demo_uts_namespaces` — [`src/bin/demo_uts_namespaces.rs`](src/bin/demo_uts_namespaces.rs)

**UTS namespace / `CLONE_NEWUTS` / Linux 2.6.19+**

Demonstrates hostname isolation: forks a child, the child calls `unshare(CLONE_NEWUTS)` to enter a fresh UTS namespace, sets the hostname to `tlpi-uts-demo`, and exits.  The parent reads its own hostname before and after — showing it is unchanged.  This is the simplest possible namespace isolation demonstration.

`[A]` — requires `CAP_SYS_ADMIN` to call `unshare(CLONE_NEWUTS)`.

**Crate usage:**
- `rustix::system::uname().nodename()` — reads the current hostname without a syscall wrapper (returns `Uname` directly, not `Result`)
- `nix::unistd::fork()` — forks in a single-threaded context; returns typed `ForkResult`
- `nix::unistd::sethostname(name)` — sets the UTS namespace hostname; requires `CAP_SYS_ADMIN`
- `nix::sys::wait::waitpid(child, None)` — reaps the child
- `libc::unshare(libc::CLONE_NEWUTS)` — creates a new UTS namespace for the calling (child) process; `rustix` does not expose `CLONE_NEWUTS` in `UnshareFlags`

Usage: `demo_uts_namespaces`

---

### `hostname` — [`src/bin/hostname.rs`](src/bin/hostname.rs)

**UTS namespace — `gethostname(2)` / `sethostname(2)` / Linux 2.6.19+**

A minimal `hostname(1)` clone.  With no arguments it reads and prints the current hostname.  With one argument it sets the hostname via `sethostname(2)` and confirms the change.  When run inside a `CLONE_NEWUTS` namespace (e.g. spawned by `ns_child_exec --uts`) the set is isolated to that namespace.  On kernels ≥ 5.2, `CAP_SYS_HOSTNAME` is sufficient; on older kernels `CAP_SYS_ADMIN` is required.

**Crate usage:**
- `rustix::system::uname().nodename()` — reads the hostname via `uname(2)`
- `nix::unistd::sethostname(&str)` — sets the hostname; wraps `sethostname(2)`

Usage:
- `hostname` — print current hostname
- `hostname <new-hostname>` — set hostname and confirm

---

### `demo_userns` — [`src/bin/demo_userns.rs`](src/bin/demo_userns.rs)

**User namespace / `CLONE_NEWUSER` / Linux 3.8+**

Shows the full lifecycle of user namespace creation with UID/GID mapping.  The parent reads its own UID/GID, forks a child, and the child enters a new user namespace via `unshare(CLONE_NEWUSER)` (which is unprivileged).  The parent then writes a one-line UID mapping (`0 <host-uid> 1`) to `/proc/<child>/uid_map` and a matching GID mapping to `/proc/<child>/gid_map`.  Before writing `gid_map` the parent must write `deny` to `/proc/<child>/setgroups` — a Linux 3.19+ requirement to prevent privilege escalation via group-list manipulation.  A pipe synchronises the two sides so the child only reads its credentials after the maps are in place.

**Crate usage:**
- `rustix::process::getuid()` / `rustix::process::getgid()` — host UID/GID (raw values used in the map entries)
- `nix::unistd::fork()`, `nix::unistd::pipe()`, `nix::unistd::read/write` — fork/sync plumbing
- `nix::sys::wait::waitpid` — parent reaps child
- `libc::unshare(libc::CLONE_NEWUSER)` — child enters a new user namespace
- `std::fs::write("/proc/<pid>/uid_map", ...)` / `std::fs::write("/proc/<pid>/setgroups", "deny")` / `std::fs::write("/proc/<pid>/gid_map", ...)` — kernel interfaces for establishing the mapping

Usage: `demo_userns`

---

### `show_creds` — [`src/bin/show_creds.rs`](src/bin/show_creds.rs)

**User namespace credentials / `/proc/self/status` / Linux 3.8+**

A diagnostic helper that prints process credentials: real/effective UID and GID, supplementary group list, and the `Uid:`, `Gid:`, `CapEff:`, `CapPrm:` lines from `/proc/self/status`.  These `/proc` lines show both the in-namespace and host (overflow) UIDs, making it easy to verify that a user-namespace mapping was applied correctly.  Intended to be exec'd inside a namespace by `ns_child_exec` or `userns_child_exec`.

**Crate usage:**
- `rustix::process::getuid/geteuid/getgid/getegid()` — typed `Uid`/`Gid` values
- `nix::unistd::getgroups()` — supplementary group list as `Vec<Gid>`
- `std::fs::read_to_string("/proc/self/status")` — namespace credential fields

Usage: `show_creds`

---

### `simple_init` — [`src/bin/simple_init.rs`](src/bin/simple_init.rs)

**PID namespace init process / `CLONE_NEWPID` / Linux 3.8+**

Every PID namespace must have a PID 1 (init) process.  If PID 1 exits, the kernel sends `SIGKILL` to every other process in the namespace and tears it down.  Init is also the re-parent target: orphaned processes (whose parent exits) are adopted by PID 1 of their namespace.  `simple_init` implements the required minimal behaviour — a `waitpid(-1)` loop that reaps all children — and exits when no children remain.  Run it as the command argument to `ns_child_exec --pid` so it becomes PID 1 in the new namespace.

**Crate usage:**
- `rustix::process::getpid()` — prints own PID (should be 1 inside the namespace)
- `nix::sys::wait::waitpid(Pid::from_raw(-1), None)` — blocks until any child changes state; `WaitStatus::Exited` / `WaitStatus::Signaled` variants decoded
- `nix::errno::Errno::ECHILD` — detected as the clean-exit condition (no more children)

Usage: `simple_init` (typically via `ns_child_exec --pid simple_init`)

---

### `pidns_init_sleep` — [`src/bin/pidns_init_sleep.rs`](src/bin/pidns_init_sleep.rs)

**PID namespace long-lived init / `CLONE_NEWPID` / Linux 3.8+**

A variant of `simple_init` that never exits voluntarily, keeping the PID namespace alive indefinitely.  It polls for zombie children with `waitpid(..., WNOHANG)` in a one-second sleep loop.  This is useful when the namespace needs to stay alive so that other processes can be attached to it via `ns_run`/`ns_exec` (`setns(2)`), which requires at least one live process inside the namespace to hold the ns fd open.

**Crate usage:**
- `rustix::process::getpid()` — self PID display
- `nix::sys::wait::waitpid(Pid::from_raw(-1), Some(WaitPidFlag::WNOHANG))` — non-blocking reap; `WaitStatus::StillAlive` and `Errno::ECHILD` both treated as "nothing to do"
- `std::thread::sleep(Duration::from_secs(1))` — keeps the process alive between reap rounds

Usage: `pidns_init_sleep` (via `ns_child_exec --pid pidns_init_sleep`)

---

### `ns_child_exec` — [`src/bin/ns_child_exec.rs`](src/bin/ns_child_exec.rs)

**Multi-namespace entry via fork + unshare + exec / All `CLONE_NEW*` / Linux 3.8+**

A Rust equivalent of the `unshare(1)` utility for interactive experimentation.  Parses `--uts`, `--ipc`, `--net`, `--pid`, `--mnt`, `--user` flags, forks a child, calls `unshare(2)` with the combined flags inside the child, then `execvp`s the supplied command.  The parent waits and prints the exit status.

Key subtlety for `--pid`: `unshare(CLONE_NEWPID)` does NOT move the calling (child) process into the new PID namespace.  It only causes the *next forked grandchild* to be PID 1 in a fresh namespace.  To run something as PID 1, the execed command must itself fork (or use `simple_init`).

`[A]` — requires `CAP_SYS_ADMIN` for all flags except `CLONE_NEWUSER`.

**Crate usage:**
- `libc::CLONE_NEWUTS/NEWIPC/NEWNET/NEWPID/NEWNS/NEWUSER` — flag constants combined via `|`
- `libc::unshare(flags)` — applied in the child after fork, before exec
- `nix::unistd::fork()`, `nix::unistd::execvp(&cmd, &argv_refs)` — fork/exec
- `nix::sys::wait::waitpid` — parent reaps

Usage: `ns_child_exec [--uts] [--ipc] [--net] [--pid] [--mnt] [--user] <cmd> [args...]`

---

### `unshare` — [`src/bin/unshare.rs`](src/bin/unshare.rs)

**`unshare(2)` — in-place namespace reassignment / All `CLONE_NEW*` / Linux 3.8+**

Unlike `ns_child_exec` (which forks and unshares the child), `unshare` calls `unshare(2)` on the **calling process itself** — no fork.  The calling process moves into the new namespace(s), then immediately `execvp`s the command.  This is exactly how the `unshare(1)` utility works.  The flag interface is identical to `ns_child_exec`.

The critical semantic difference from `ns_child_exec`: with `--pid`, the calling process still belongs to the old PID namespace — `unshare(CLONE_NEWPID)` only takes effect for the next `fork()`.  The exec'd command is therefore in the old PID namespace unless it forks a grandchild.

`[A]` — requires `CAP_SYS_ADMIN` for most flags; `CLONE_NEWUSER` is unprivileged.

**Crate usage:**
- `libc::unshare(flags)` — directly on the calling process, no fork
- `nix::unistd::execvp` — replaces the calling process image after unshare
- `libc::CLONE_NEW*` constants — same flag set as `ns_child_exec`

Usage: `unshare [--uts] [--ipc] [--net] [--pid] [--mnt] [--user] <cmd> [args...]`

---

### `ns_run` — [`src/bin/ns_run.rs`](src/bin/ns_run.rs)

**`setns(2)` by PID + namespace type / All `CLONE_NEW*` / Linux 3.0+**

Implements the core of `nsenter(1)`.  Takes a PID and a namespace type string (`uts`, `ipc`, `net`, `pid`, `mnt`, `user`), opens `/proc/<pid>/ns/<type>`, calls `setns(2)` to join that namespace, then `execvp`s the command.  The `nstype_to_flag` helper maps the string to the corresponding `CLONE_NEW*` constant, which is passed as the second argument to `setns` to let the kernel validate the fd type.

`[A]` — `setns(2)` requires `CAP_SYS_ADMIN` for most namespace types.

**Crate usage:**
- `libc::setns(fd, nstype_flag)` — joins the namespace; `nstype_flag` is validated by the kernel against the fd's actual namespace type
- `std::fs::File::open("/proc/<pid>/ns/<type>")` — opens the namespace fd
- `std::os::fd::AsRawFd` — extracts the raw fd for the `libc::setns` call
- `nix::unistd::execvp` — executes the command inside the joined namespace

Usage: `ns_run <pid> <ns-type> <cmd> [args...]`
Example: `ns_run 1234 uts bash`

---

### `ns_exec` — [`src/bin/ns_exec.rs`](src/bin/ns_exec.rs)

**`setns(2)` by explicit file path / All namespace types / Linux 3.0+**

A companion to `ns_run` that accepts namespace file paths directly (e.g. `/proc/1234/ns/uts`) instead of a PID + type pair.  This allows joining namespaces from different PIDs in a single invocation and works when the namespace path is known from any source (not just `/proc`).  For each path, opens the file and calls `setns(fd, 0)` — passing `0` as the nstype tells the kernel to infer the type from the fd, avoiding the need to know the type up front.  After all joins succeed, `execvp`s the command.

`[A]` — `setns(2)` requires `CAP_SYS_ADMIN` for most namespace types.

**Crate usage:**
- `libc::setns(fd, 0)` — `nstype=0` means "infer from fd"; valid for any namespace type
- `std::fs::File::open(ns_path)` — opens each namespace file
- `std::os::fd::AsRawFd` — raw fd extraction
- `nix::unistd::execvp` — exec into joined namespace(s)

Usage: `ns_exec <ns-file> [<ns-file>...] -- <cmd> [args...]`
Example: `ns_exec /proc/1234/ns/uts /proc/1234/ns/mnt -- bash`

---

### `multi_pidns` — [`src/bin/multi_pidns.rs`](src/bin/multi_pidns.rs)

**Nested PID namespaces / `CLONE_NEWPID` / Linux 3.8+**

Demonstrates the PID namespace hierarchy.  A process in an outer namespace can see all inner-namespace processes (with outer-namespace PIDs); an inner process cannot see outer processes.  The binary builds a two-level nest:

1. Level 0 calls `unshare(CLONE_NEWPID)` — the next fork creates level-1's PID 1.
2. Level-1 child calls `unshare(CLONE_NEWPID)` again — the next fork creates level-2's PID 1.
3. At each level, `NStgid` from `/proc/self/status` is printed.  `NStgid` lists all PIDs for the process from the innermost namespace outward, making the multi-level identity explicit.

This illustrates that a process has a different PID at each namespace level it belongs to, and that `unshare(CLONE_NEWPID)` does not move the caller — only the next forked child gets PID 1.

`[A]` — requires `CAP_SYS_ADMIN` (or a user namespace granting it).

**Crate usage:**
- `rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWPID)` — typed `unshare` wrapper; `unsafe` because it can break invariants in multi-threaded code
- `nix::unistd::fork()` — twice: level 0→1 and level 1→2
- `nix::sys::wait::waitpid` — each level reaps its direct child
- `std::fs::read_to_string("/proc/self/status")` — to extract the `NStgid:` line

Usage: `multi_pidns`

---

### `userns_setns_test` — [`src/bin/userns_setns_test.rs`](src/bin/userns_setns_test.rs)

**`setns(2)` restrictions for user namespaces / `CLONE_NEWUSER` / Linux 3.8+**

Exercises the two key `setns` restrictions for user namespaces:

1. **Descendant only**: a process can only `setns` into a user namespace that is a descendant of its current user namespace.
2. **Sibling restriction**: from inside namespace-1, entering namespace-2 (a sibling sharing the same parent) is rejected with `EPERM`.

The binary runs four sub-tests:
- **Test 1**: `setns(-1, CLONE_NEWUSER)` → expects `EBADF` (or `EPERM` in a restricted container where the kernel checks privileges before fd validity).
- **Test 2**: `setns(own ns fd, CLONE_NEWUSER)` → no-op re-entry of own namespace.
- **Test 3 (via helper fork)**: parent joins a child user namespace (descendant) → expected to succeed.
- **Test 4 (continuation)**: from inside namespace-1, attempts to enter sibling namespace-2 → expects `EPERM`.

Pipe-based synchronisation ensures namespace fds are opened while the child processes are still alive (namespace objects exist only as long as a process is inside them or a fd refers to them).

`[A]` — forks multiple children and modifies namespace state.

**Crate usage:**
- `libc::setns(fd, libc::CLONE_NEWUSER)` — all `setns` calls
- `libc::unshare(libc::CLONE_NEWUSER)` — children enter new user namespaces
- `rustix::fd::OwnedFd` — typed owned file descriptors for pipe ends
- `nix::unistd::fork/pipe/read/write` — process and sync plumbing
- `std::os::linux::fs::MetadataExt::st_ino()` — inode comparison to confirm two namespace fds refer to distinct namespaces

Usage: `userns_setns_test`

---

### `t_setns_userns` — [`src/bin/t_setns_userns.rs`](src/bin/t_setns_userns.rs)

**`setns(2)` into a descendant user namespace / `CLONE_NEWUSER` / Linux 3.8+**

A focused test of the "descendant" rule: a process can join a user namespace it created (a descendant of the init user namespace).

Steps:
1. Fork a child that calls `unshare(CLONE_NEWUSER)` and pauses.
2. Parent writes `uid_map`, `setgroups deny`, and `gid_map` for the child.
3. Parent opens `/proc/<child>/ns/user` and calls `setns(fd, CLONE_NEWUSER)`.
4. After joining, parent prints its new UID/GID (should reflect the mapping: UID 0 inside the namespace).
5. Child is killed with `SIGTERM` and reaped.

`nix::unistd::pause()` is used in the child to hold the namespace open without polling.

`[A]` — modifies the calling process's user namespace; run inside a container.

**Crate usage:**
- `rustix::process::getuid/getgid` — host UID/GID for mapping construction
- `libc::unshare(libc::CLONE_NEWUSER)` — child creates user namespace
- `libc::setns(ns_fd, libc::CLONE_NEWUSER)` — parent joins child's namespace
- `nix::unistd::fork/pipe/write/read/pause` — fork and synchronisation
- `nix::sys::signal::kill(child, Signal::SIGTERM)` — terminates the child after test
- `nix::sys::wait::waitpid` — reaps the child

Usage: `t_setns_userns`

---

### `userns_child_exec` — [`src/bin/userns_child_exec.rs`](src/bin/userns_child_exec.rs)

**User namespace with UID/GID mapping + multi-namespace exec / `CLONE_NEWUSER` + others / Linux 3.8+**

Combines user-namespace UID/GID mapping (from `demo_userns`) with the multi-namespace exec pattern (from `ns_child_exec`).  Accepts a combined flag string (`-Uuimnp`) where `U` adds `CLONE_NEWUSER` and `u/i/m/n/p` add UTS/IPC/mnt/net/PID namespaces respectively.

When `-U` is present, the parent writes `uid_map`, `setgroups deny`, and `gid_map` before signalling the child to proceed.  This ensures the exec'd command starts with fully-mapped credentials (UID 0 / GID 0 inside the namespace).  The pipe-based synchronisation prevents the child from exec'ing before the maps are ready.

`[A]` — creates namespaces; run inside a container.

**Crate usage:**
- `rustix::process::getuid/getgid` — host UID/GID for mapping entries
- `libc::unshare(flags)` — child applies all requested `CLONE_NEW*` flags
- `libc::CLONE_NEWUSER/NEWUTS/NEWIPC/NEWNS/NEWNET/NEWPID` — constants assembled by `parse_flags`
- `nix::unistd::fork/pipe/read/write/execvp` — fork/sync/exec
- `nix::sys::wait::waitpid` — parent reaps child
- `std::fs::write("/proc/<pid>/{uid_map,setgroups,gid_map}")` — kernel UID/GID mapping interface

Usage: `userns_child_exec [-Uuimnp] <cmd> [args...]`
Example: `userns_child_exec -Uu show_creds` (new user + UTS namespace; run `show_creds` inside)

---

### `ns_capable` — [`src/bin/ns_capable.rs`](src/bin/ns_capable.rs)

**Capability sets inside a namespace / `caps` crate / Linux 3.8+**

Shows all five Linux capability sets (Permitted, Inheritable, Effective, Bounding, Ambient) formatted as sorted comma-separated lists, plus UID/GID and the raw `CapEff`/`CapPrm`/`CapBnd` hex fields from `/proc/self/status`.  The key pedagogical point: inside a user namespace where the process is mapped to UID 0, `CapEff` reflects namespace-local root privileges — but those capabilities do not extend outside the namespace.

Intended to be exec'd inside a namespace by `userns_child_exec` to confirm that `CAP_SYS_ADMIN` and other capabilities are present within the mapped context.

**Crate usage:**
- `caps::read(None, CapSet::Permitted/Inheritable/Effective/Bounding/Ambient)` — reads capability sets via the `caps` crate (wraps `capget(2)`)
- `caps::has_cap(None, CapSet::Effective, Capability::CAP_SYS_ADMIN)` — targeted query for the most relevant capability
- `caps::runtime::ambient_set_supported()` — kernel ≥ 4.3 check before reading the ambient set
- `rustix::process::getuid/geteuid/getgid/getegid` — identity display
- `std::fs::read_to_string("/proc/self/status")` — raw hex capability fields

Usage: `ns_capable`

---

### `cred_launcher` — [`src/bin/cred_launcher.rs`](src/bin/cred_launcher.rs)

**Credential switching before exec / `setresuid(2)` + `setresgid(2)` / TLPI §28.4**

Drops privileges by setting all three UID slots (real, effective, saved) and all three GID slots to the specified values using `setresuid(2)` / `setresgid(2)`, then `execvp`s a command.  Setting all three prevents privilege re-escalation via the saved set-user-ID.  GID must be dropped before UID to avoid losing the privilege needed to call `setresgid`.  The optional `-v` flag prints credentials and capability bitmasks from `/proc/self/status` before and after the switch.

Most useful inside a user namespace where the process is mapped to UID 0 and needs to further narrow its identity before exec.

`[A]` — requires `CAP_SETUID`/`CAP_SETGID` or a user namespace granting them.

**Crate usage:**
- `nix::unistd::setresgid(g, g, g)` — sets real, effective, and saved GID atomically; `nix::unistd::Gid::from_raw(gid)`
- `nix::unistd::setresuid(u, u, u)` — sets real, effective, and saved UID atomically; `nix::unistd::Uid::from_raw(uid)`
- `nix::unistd::getuid/geteuid/getgid/getegid` — credential display in verbose mode
- `nix::unistd::execvp` — exec after credential switch
- `std::fs::read_to_string("/proc/self/status")` — capability fields for verbose output

Usage: `cred_launcher [-u UID] [-g GID] [-v] -- <cmd> [args...]`
Example: `cred_launcher -u 1000 -g 1000 -v -- id`

---

### `time_namespace` — [`src/bin/time_namespace.rs`](src/bin/time_namespace.rs)

**Time namespace / `CLONE_NEWTIME` / Linux 5.6+**

Demonstrates the newest (Linux 5.6) namespace type.  A time namespace provides per-process-tree offsets for `CLOCK_MONOTONIC` and `CLOCK_BOOTTIME`.  The key creation sequence:

1. Call `unshare(CLONE_NEWTIME)` — the caller stays in the original namespace; only the **next forked child** enters the new one.
2. Write offset lines to `/proc/self/timens_offsets` *before* the first child is forked.  Format: `boottime <offset_sec> <offset_nsec>`.
3. Fork the child — it executes inside the new time namespace with `CLOCK_BOOTTIME` shifted by the configured amount.

The binary configures a +1000 second offset and confirms the child's `clock_gettime(CLOCK_BOOTTIME)` reading is approximately 1000 seconds ahead of the parent's.

`[A]` — requires `CAP_SYS_ADMIN` and Linux ≥ 5.6.

**Crate usage:**
- `rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWTIME)` — typed `unshare` for time namespaces
- `libc::clock_gettime(libc::CLOCK_BOOTTIME, &raw mut ts)` — raw `clock_gettime(2)` with `libc::timespec`; `rustix` does not expose `CLOCK_BOOTTIME` in a stable high-level API for this pattern
- `std::fs::write("/proc/self/timens_offsets", ...)` — kernel interface for setting the offset before the first child is forked
- `nix::unistd::fork()`, `nix::sys::wait::waitpid` — fork/reap

Usage: `time_namespace`

---

## `[A]`-tagged binaries requiring `CAP_SYS_ADMIN`

The following binaries modify namespace state and must run inside a privileged container or with `CAP_SYS_ADMIN`:

| Binary | Reason |
|--------|--------|
| `demo_uts_namespaces` | `unshare(CLONE_NEWUTS)` |
| `demo_userns` | `unshare(CLONE_NEWUSER)` + uid/gid map write |
| `ns_child_exec` | `unshare` with multiple `CLONE_NEW*` flags |
| `ns_run` | `setns(2)` into existing namespace |
| `ns_exec` | `setns(2)` into explicit namespace paths |
| `unshare` | `unshare(2)` on calling process |
| `multi_pidns` | `unshare(CLONE_NEWPID)` × 2, nested fork |
| `userns_setns_test` | fork × 3, `setns(CLONE_NEWUSER)` |
| `t_setns_userns` | `unshare + setns` for user namespace |
| `userns_child_exec` | multi-namespace unshare + uid/gid map |
| `cred_launcher` | `setresuid/setresgid` (needs `CAP_SETUID/SETGID`) |
| `time_namespace` | `unshare(CLONE_NEWTIME)` (Linux 5.6+) |
| `pidns_init_sleep` | intended to run as PID 1 in a PID namespace |
| `simple_init` | intended to run as PID 1 in a PID namespace |

Run destructive tests:

```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p namespaces --include-ignored
```

---

## Key kernel behaviour notes

**`unshare(CLONE_NEWPID)` and `unshare(CLONE_NEWTIME)` do not move the calling process.**
Both flags schedule the new namespace for the *next forked child*.  The calling process remains in its current namespace.  This is distinct from `CLONE_NEWUTS`, `CLONE_NEWUSER`, etc., which take effect immediately on the calling process.

**`/proc/PID/setgroups` must be written before `gid_map`.**
Since Linux 3.19, writing `deny` to `/proc/<pid>/setgroups` is required before writing `gid_map` to prevent an unprivileged process from dropping supplementary groups to circumvent permission checks.

**User namespace sibling restriction.**
`setns(2)` into a user namespace only succeeds if the target is a *descendant* of the caller's current user namespace.  Attempting to enter a sibling (same parent, different namespace object) returns `EPERM`.

**Namespace fd lifetime.**
A `/proc/PID/ns/<type>` fd keeps the namespace alive even after all processes inside it exit.  This is used in `userns_setns_test` and `t_setns_userns` to hold namespaces open while parent-side setup completes.

**Inode uniqueness.**
Each namespace object has a unique inode number on the `nsfs` filesystem.  `st_ino()` on a `/proc/PID/ns/<type>` file gives this inode; two fds with the same inode refer to the same namespace.  Used in `userns_setns_test` to assert that two sibling namespaces are distinct.
