# cgroups — Control Groups v2 (TLPI §49 supplement)

Cgroup v2 (Linux 4.5+) introduced the unified hierarchy: a single tree rooted at
`/sys/fs/cgroup` replaces the per-controller trees of cgroup v1.  Resource controllers
(`cpu`, `memory`, `io`, `pids`, `freezer`, …) are enabled per cgroup by writing to
`cgroup.subtree_control`; a child cgroup inherits only the controllers that its parent
explicitly delegates.  Processes are moved into a cgroup by writing their PID to
`cgroup.procs`.

Key interface files used across these binaries:

| File | Purpose |
|---|---|
| `cgroup.controllers` | Controllers active in this cgroup (read-only) |
| `cgroup.subtree_control` | Controllers delegated to child cgroups (write `+cpu -memory`) |
| `cgroup.procs` | Move a PID into the cgroup; list current PIDs |
| `cgroup.kill` | Write `1` to SIGKILL every process in the subtree (Linux 5.14+) |
| `cgroup.freeze` | Write `1`/`0` to suspend/resume all processes (Linux 5.2+) |
| `memory.max` | Hard memory limit; exceeding it triggers the OOM killer |
| `memory.current` | Current RSS of the cgroup |
| `memory.oom.group` | Kill the whole cgroup when any member triggers OOM (Linux 5.4+) |
| `pids.max` | Maximum number of alive PIDs in the subtree |
| `<resource>.pressure` | PSI stall metrics — `some`/`full` over 10 s/60 s/300 s windows |

TLPI reference: Chapter 49 supplement (cgroups v2).  
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html  
TLPI book home: https://man7.org/tlpi/

---

## Binaries

### `view_v2_cgroups` — [`src/bin/view_v2_cgroups.rs`](src/bin/view_v2_cgroups.rs)
**cgroup v2 hierarchy walker (TLPI §49.2)**

Recursively walks the cgroup v2 unified hierarchy from a given root (default
`/sys/fs/cgroup`) and prints each cgroup directory with the set of resource
controllers that are active in it.

**Linux concept demonstrated:**  
In the v2 unified hierarchy every directory under `/sys/fs/cgroup` is a cgroup.
The file `cgroup.controllers` inside each directory lists only the controllers
that the kernel has enabled for that particular node — a child cgroup only sees
controllers that its parent has delegated via `cgroup.subtree_control`.  Walking
the tree and reading `cgroup.controllers` at each level reveals how resource
management authority is distributed across the hierarchy.

**Crate / API usage:**
- `std::fs::read_to_string` — reads `cgroup.controllers` (a plain text file in
  the cgroup pseudo-filesystem; the kernel returns the string on each `read(2)`
  call).
- `std::fs::read_dir` + `DirEntry::file_type` — iterates directory entries to
  discover child cgroups; files are skipped, only directories are recursed into.

**Usage:**
```
view_v2_cgroups [root]
```

---

### `alloc_mem` — [`src/bin/alloc_mem.rs`](src/bin/alloc_mem.rs)
**Memory allocator for OOM testing (TLPI §49.3) `[A]`**

Allocates a user-specified number of MiB and touches every page to force physical
RSS growth, then holds the allocation indefinitely.  Designed to be run inside a
cgroup with a `memory.max` limit set so that the kernel OOM-killer can be observed
in action.

**Linux concept demonstrated:**  
Cgroup v2's `memory.max` sets a hard limit on the RSS of all processes in the
cgroup.  When any allocation pushes the cgroup past `memory.max`, the kernel
invokes the OOM killer and selects a victim process in the cgroup to terminate.
Simply calling `malloc` is not enough to observe this — the allocator must
actually touch every page (`mmap`/`mfault`) to make the kernel account the pages
to the cgroup's memory controller.  This binary does that by writing sequentially
through the entire buffer during allocation.

**Crate / API usage:**
- `Vec::with_capacity` + sequential push — forces page faults on every 4 KiB page,
  driving the cgroup's `memory.current` up incrementally.  No `rustix`/`nix`/`libc`
  calls are needed; the RSS growth is a side-effect of the page-fault path inside
  the kernel memory controller.
- `std::thread::sleep` in a loop — holds the allocation alive and re-reads one
  middle-of-buffer byte every 10 s to hint to the kernel that the pages are still
  in active use.

**Usage:**
```
alloc_mem <size_mb>
# Example: alloc_mem 100   — allocate and touch 100 MiB
```

> `[A]` — requires a cgroup with `memory.max` set and `TLPI_ALLOW_DESTRUCTIVE=1` for
> the related test.

---

### `psi_monitor` — [`src/bin/psi_monitor.rs`](src/bin/psi_monitor.rs)
**Pressure Stall Information reader (TLPI §49.5)**

Reads and formats the PSI (Pressure Stall Information) metrics from
`memory.pressure`, `cpu.pressure`, and `io.pressure` files in a cgroup (default:
the root cgroup).  Also prints `memory.current` if present.

**Linux concept demonstrated:**  
PSI (Linux 4.20+) quantifies resource contention by measuring the fraction of
time tasks are stalled waiting for a resource:

- `some` — at least one task is stalled (some tasks are runnable, others wait).
- `full` — all non-idle tasks are stalled simultaneously (the resource is a
  complete bottleneck).

Each metric is reported as three exponentially weighted moving averages over 10 s,
60 s, and 300 s windows, expressed as a percentage.  PSI files appear at both the
system level (`/proc/pressure/`) and per-cgroup under the v2 hierarchy.

**Crate / API usage:**
- `std::fs::read_to_string` — reads `<resource>.pressure` pseudo-files.  The
  kernel synthesises the stall percentages on each `read(2)`; no polling loop is
  required for a snapshot.
- `std::fs::read_to_string` on `memory.current` — reads the live RSS counter of
  the cgroup's memory controller.

**Usage:**
```
psi_monitor [cgroup_path]
# Default: /sys/fs/cgroup
```

---

### `cgroup_kill` — [`src/bin/cgroup_kill.rs`](src/bin/cgroup_kill.rs)
**Atomic SIGKILL to an entire cgroup subtree (TLPI §49.6) `[A]`**

Writes `1` to the `cgroup.kill` file of the specified cgroup, causing the kernel
to deliver `SIGKILL` to every process in the cgroup and all its descendants
atomically.

**Linux concept demonstrated:**  
Before Linux 5.14, terminating all processes in a cgroup required iterating
`cgroup.procs`, sending `SIGKILL` to each PID, and then re-checking because new
processes could have been added concurrently (a classic TOCTOU race).  The
`cgroup.kill` interface (Linux 5.14+) eliminates this race: the kernel holds a
lock over the entire subtree, delivers `SIGKILL` to every existing and newly
forked process, and only returns after all signals have been queued.  A single
`write(2)` of the byte `1` is the complete operation.

**Crate / API usage:**
- `std::fs::write` — writes the byte `"1"` to `cgroup.kill`.  This is a single
  `write(2)` syscall on a pseudo-file; the kernel processes the signal delivery
  inside the VFS write handler.

**Usage:**
```
cgroup_kill <cgroup_path>
# Example: cgroup_kill /sys/fs/cgroup/mytestcgroup
```

> `[A]` — requires write access to the target cgroup (`CAP_DAC_OVERRIDE` or
> ownership) and Linux 5.14+.

---

### `cgroup_freeze` — [`src/bin/cgroup_freeze.rs`](src/bin/cgroup_freeze.rs)
**Freeze / thaw all processes in a cgroup (TLPI §49) `[A]`**

Writes `1` (freeze) or `0` (thaw) to the `cgroup.freeze` file of the specified
cgroup, suspending or resuming every process in the subtree.  Reads the file back
to confirm the kernel accepted the new state.

**Linux concept demonstrated:**  
`cgroup.freeze` (Linux 5.2+) delivers the equivalent of `SIGSTOP` to every
process in the cgroup and all its descendants simultaneously, with no race
condition.  Unlike `kill -STOP <pid>`, the freeze is applied atomically across
the entire subtree and persists for newly-forked children as well.  This makes
it safe to snapshot or inspect a running workload without any process escaping.
Reading back `cgroup.freeze` after writing lets the caller verify that the
transition completed; the kernel will block the write until the freeze state is
consistent.

**Crate / API usage:**
- `std::fs::write` — writes `"1\n"` or `"0\n"` to `cgroup.freeze`.  A newline
  is included because some kernel pseudo-file parsers require it.
- `std::fs::read_to_string` — reads `cgroup.freeze` back to confirm the new
  state.

**Usage:**
```
cgroup_freeze <cgroup_path> <0|1>
# Example: cgroup_freeze /sys/fs/cgroup/mytestcgroup 1
```

> `[A]` — requires write access to the target cgroup and Linux 5.2+.

---

### `oom_group` — [`src/bin/oom_group.rs`](src/bin/oom_group.rs)
**Enable group OOM kill for a cgroup (TLPI §49) `[A]`**

Writes `1` (enable) or `0` (disable) to `memory.oom.group` of the specified
cgroup.  When enabled, any OOM event in the cgroup causes the kernel to kill
every process in the subtree simultaneously rather than selecting a single
victim.

**Linux concept demonstrated:**  
The default OOM behaviour in cgroup v2 selects one victim process per OOM event.
If a cgroup hosts a tightly coupled workload (e.g., a container with multiple
cooperating processes), surviving a partial kill can leave the workload in an
inconsistent state — some processes dead, others still running against shared
resources.  `memory.oom.group` (Linux 5.4+) changes the semantics so that the
entire cgroup is treated as a unit: one OOM event kills everything atomically,
making clean-up and restart logic straightforward.

**Crate / API usage:**
- `std::fs::write` — writes `"1\n"` or `"0\n"` to `memory.oom.group`.
- `std::fs::read_to_string` — reads the file back to confirm the setting was
  accepted.

**Usage:**
```
oom_group <cgroup_path> <0|1>
# Example: oom_group /sys/fs/cgroup/mytestcgroup 1
```

> `[A]` — requires write access to the target cgroup and Linux 5.4+.

---

### `fork_bomb` — [`src/bin/fork_bomb.rs`](src/bin/fork_bomb.rs)
**Hit the `pids.max` limit of the current cgroup (TLPI §49.4) `[A]`**

Reads the current `pids.max` from the process's own cgroup via
`/proc/self/cgroup`, then forks in a tight loop until `fork(2)` returns `EAGAIN`,
which signals that the `pids` controller has denied the fork because `pids.max`
has been reached.  Each child exits immediately; the parent reaps it before
forking again, so the live-process count stays at ≤ 2 at any point.

**Linux concept demonstrated:**  
The cgroup v2 `pids` controller enforces an upper bound on the total number of
alive PIDs in a subtree.  When a `fork(2)`, `clone(2)`, or `clone3(2)` call would
cause the count to exceed `pids.max`, the kernel returns `EAGAIN` to the caller
without creating the new process.  This is the primary mechanism container
runtimes use to prevent fork-bomb attacks.

`/proc/self/cgroup` on a cgroup v2 system contains a single line of the form
`0::<path>`, where `<path>` is the cgroup's relative path under `/sys/fs/cgroup`.
The binary uses this to locate its own `pids.max` file and report the configured
limit before starting.

**Crate / API usage:**
- `std::fs::read_to_string("/proc/self/cgroup")` — reads the process's own cgroup
  membership to locate `pids.max` under `/sys/fs/cgroup`.
- `nix::unistd::fork()` — typed wrapper around `fork(2)`; returns a `ForkResult`
  enum (`Parent { child }` / `Child`) so the two execution paths are handled
  exhaustively with `match`.
- `nix::sys::wait::waitpid` — reaps each child immediately to prevent zombie
  accumulation and keep the live-PID count at ≤ 2.
- `nix::errno::Errno::EAGAIN` — matched explicitly to detect the `pids.max`
  ceiling; any other error is propagated as an unexpected failure.

**Usage:**
```
fork_bomb
```

> `[A]` — must be run inside a cgroup with `pids.max` set to a small value (e.g.,
> `echo 20 > /sys/fs/cgroup/mytestcgroup/pids.max`).  Running without a limit will
> exhaust the system PID table.  The related test requires `TLPI_ALLOW_DESTRUCTIVE=1`.

---

## Crate note: `cgroups-rs` not used

Despite being listed in `plan.md` as a candidate, none of the binaries in this
chapter use the `cgroups-rs` crate.  All resource controller interaction is done
directly via `std::fs` reads and writes against the cgroup v2 pseudo-filesystem
under `/sys/fs/cgroup`.  This is intentional: the cgroup v2 interface is entirely
file-based, so `std::fs::{read_to_string, write, read_dir}` are both sufficient
and lower-overhead than pulling in an additional crate.

The `nix` crate is used only in `fork_bomb` for `fork(2)`, `waitpid(2)`, and
typed `Errno` matching.  All other binaries depend solely on `std` and `anyhow`.
