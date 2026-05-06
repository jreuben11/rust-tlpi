# procpri — Process Priorities and Scheduling (TLPI §35)

This crate implements the process-priority and CPU-scheduling examples from Chapter 35 of
*The Linux Programming Interface*. It covers two distinct but related subsystems:

1. **Nice values and the CFS scheduler** — the default time-sharing scheduler that all
   ordinary processes use (`SCHED_OTHER`).
2. **POSIX real-time scheduling** — the `SCHED_FIFO`, `SCHED_RR`, `SCHED_BATCH`, and
   `SCHED_IDLE` policies, plus hard CPU-affinity pinning.

TLPI reference: [Chapter 35](https://man7.org/tlpi/) (§35).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Background

### CFS and nice values

The Linux **Completely Fair Scheduler** (CFS) is the default scheduler for all threads
running under `SCHED_OTHER`. CFS tracks "virtual runtime" (vruntime) per thread: threads
with low vruntime are scheduled first, creating proportional-share fairness. A thread's
CFS weight is derived from its **nice value** via an exponential table:

```
weight[nice] = 1024 / (1.25 ^ nice)
```

A nice value of 0 (default) yields weight 1024. Decreasing nice by 1 multiplies the
weight by 1.25 (more CPU); increasing by 1 divides by 1.25 (less CPU). The range is
−20 (highest priority, requires `CAP_SYS_NICE`) to +19 (lowest). A nice-10 thread gets
roughly 9× the CPU time of a nice+10 thread on the same runqueue.

`getpriority(2)` / `setpriority(2)` operate on these values. The kernel clamps requests to
the allowed range and the caller's `RLIMIT_NICE` resource limit.

### Real-time scheduling policies

| Policy | Description |
|--------|-------------|
| `SCHED_FIFO` | Run until voluntarily yielding or preempted by a higher-priority RT thread. No time quantum. |
| `SCHED_RR` | Like FIFO but with a time quantum; equal-priority threads round-robin among themselves. |
| `SCHED_BATCH` | Hints to the scheduler that the thread is batch/compute-bound; CFS gives it slightly lower weighting. |
| `SCHED_IDLE` | Extremely low priority; runs only when no other runnable thread exists. |

`SCHED_FIFO` and `SCHED_RR` threads have static priority in the range 1–99. They
unconditionally preempt all `SCHED_OTHER`/`BATCH`/`IDLE` threads. Within the real-time
runqueue, priority 99 is highest. Changing to a real-time policy requires `CAP_SYS_NICE`
or a non-zero `RLIMIT_RTPRIO` resource limit.

### CPU affinity

The kernel maintains a `struct cpumask` per thread that constrains which CPUs can run it.
`sched_setaffinity(2)` / `sched_getaffinity(2)` expose this as a `cpu_set_t` bitmask
(up to 1024 bits in glibc). Bit N set means the thread may execute on logical CPU N. On
migration, the kernel moves the thread at the next scheduling tick; if the thread is
currently executing on a CPU removed from the mask, it is migrated immediately.

---

## Binaries

### `t_setpriority` — [`src/bin/t_setpriority.rs`](src/bin/t_setpriority.rs)

**TLPI §35.1** | C source: [`t_setpriority.c`](https://man7.org/tlpi/code/online/dist/procpri/t_setpriority.c.html)

Demonstrates `setpriority(2)` and `getpriority(2)` for process, process-group, and
user-wide nice-value changes. The program sets the requested nice value, then reads it
back to show what the kernel actually accepted (it may be clamped).

`setpriority(2)` accepts three `which` constants:
- `PRIO_PROCESS` — targets one thread group (identified by PID).
- `PRIO_PGRP` — targets every process in the process group (identified by PGID).
- `PRIO_USER` — targets every process owned by the given UID.

In all cases `who = 0` means the calling entity (process, pgroup, or user).

**Crate usage:**

- `rustix::process::{Pid, Uid}` — typed wrappers for raw PID/UID values; avoids
  accidentally passing a UID where a PID is expected.
- `rustix::process::{setpriority_process, setpriority_pgrp, setpriority_user}` — safe
  wrappers for `setpriority(2)` parameterised by target type. Rustix dispatches the
  correct `PRIO_*` constant automatically so the caller never touches `libc::PRIO_PROCESS`
  etc. directly.
- `rustix::process::{getpriority_process, getpriority_pgrp, getpriority_user}` — wrap
  `getpriority(2)`. The raw syscall encodes errors as `errno` with a return of -1; rustix
  detects this and returns `Err(Errno)` so callers never mistake a −1 nice value for an
  error.

**Usage:**
```
t_setpriority {p|g|u} who priority
    p = process, g = process group, u = user
    who = 0 means the calling entity
```

---

### `sched_view` — [`src/bin/sched_view.rs`](src/bin/sched_view.rs)

**TLPI §35.3** | C source: [`sched_view.c`](https://man7.org/tlpi/code/online/dist/procpri/sched_view.c.html)

Prints the scheduling policy and static priority for one or more PIDs. Useful for
inspecting arbitrary processes and for verifying the effect of `sched_set`.

`sched_getscheduler(2)` returns the policy integer (`SCHED_OTHER`, `SCHED_FIFO`, etc.)
for the given thread. `sched_getparam(2)` fills a `sched_param { sched_priority }` struct:
the priority field is only meaningful for real-time policies; for `SCHED_OTHER` / `BATCH`
/ `IDLE` it is always 0 (the CFS priority is the nice value, stored separately).

`MaybeUninit<libc::sched_param>` is used to allocate the struct without
zero-initialising it first, matching the C idiom of passing a pointer to an uninitialised
`sched_param`. After `sched_getparam` returns 0, `assume_init()` is safe because the
kernel has filled every byte of the struct.

**Crate usage:**

- `libc::sched_getscheduler` / `libc::sched_getparam` — used directly because `nix 0.29`
  does not wrap `sched_getscheduler` or `sched_getparam` (nix only wraps affinity and
  `sched_yield`). `rustix` likewise does not expose these calls.
- `libc::{SCHED_OTHER, SCHED_RR, SCHED_FIFO, SCHED_BATCH, SCHED_IDLE}` — policy
  constants matched in the `policy_name` function.
- `std::mem::MaybeUninit` — prevents the compiler from requiring a needless
  zero-initialisation of `sched_param` before passing it to a C function that fills it.

**Usage:**
```
sched_view pid...
```

---

### `sched_set` — [`src/bin/sched_set.rs`](src/bin/sched_set.rs)

**TLPI §35.2** | C source: [`sched_set.c`](https://man7.org/tlpi/code/online/dist/procpri/sched_set.c.html)

Sets the scheduling policy and static priority for one or more processes atomically via a
single `sched_setscheduler(2)` call per target. If no PIDs are given, applies to the
calling process (PID 0).

`sched_setscheduler(2)` atomically replaces both the policy and the `sched_priority` in
one syscall. This is important: changing policy and priority in two separate calls could
leave the thread briefly in an inconsistent state (e.g., `SCHED_FIFO` with priority 0,
which the kernel rejects anyway). For `SCHED_OTHER`, `SCHED_BATCH`, and `SCHED_IDLE` the
priority **must** be 0; for `SCHED_FIFO` and `SCHED_RR` it must be in 1–99. The kernel
returns `EINVAL` otherwise.

**Crate usage:**

- `libc::sched_setscheduler` — used directly because `nix 0.29` does not wrap
  `sched_setscheduler` (confirmed by inspecting nix's feature matrix). The call requires
  a raw `*const sched_param`; `&raw const sp` (Rust 2024 edition raw reference syntax)
  avoids the deprecated `&sp as *const _` form.
- `libc::{SCHED_RR, SCHED_FIFO, SCHED_BATCH, SCHED_IDLE, SCHED_OTHER}` — policy
  constants; nix does not re-export these for the setscheduler path.
- `libc::sched_param` — the `struct sched_param { sched_priority: c_int }` C type;
  constructed directly on the Rust stack.

**Usage:**
```
sched_set policy priority [pid...]
    policy: r=RR, f=FIFO, b=BATCH, i=IDLE, o=OTHER
    priority: 0 for SCHED_OTHER/BATCH/IDLE; 1-99 for SCHED_FIFO/RR
```

---

### `demo_sched_fifo` — [`src/bin/demo_sched_fifo.rs`](src/bin/demo_sched_fifo.rs)

**TLPI §35.3 exercise** | C source: [`demo_sched_fifo.c`](https://man7.org/tlpi/code/online/dist/procpri/demo_sched_fifo.c.html)

A live demonstration of `SCHED_FIFO` FIFO preemption semantics. The process pins both
itself and a child to the same CPU (to force serialisation on SMP hardware), elevates to
`SCHED_FIFO` minimum priority, then `fork(2)`s. Both parent and child burn CPU in a loop,
calling `sched_yield(2)` once per second of CPU time. Because `SCHED_FIFO` has no time
quantum, the currently-running process continues uninterrupted until it calls
`sched_yield(2)`, at which point the other process gets the CPU — demonstrating pure FIFO
ordering on a single core.

Key implementation details:

- **CPU pinning before fork:** `sched_setaffinity` is called before `fork(2)`. The child
  inherits the affinity mask, guaranteeing both processes run on CPU 1. Without this, on
  an SMP kernel they could run in true parallel on different cores, making FIFO ordering
  invisible.
- **`RLIMIT_CPU` safety wall:** `setrlimit(RLIMIT_CPU, 50)` caps both processes at 50
  seconds of CPU time total. This prevents the RT loop from hanging the system if the
  `sched_yield` logic has a bug.
- **`sched_get_priority_min(SCHED_FIFO)`:** Linux guarantees the minimum `SCHED_FIFO`
  priority is 1. Using the minimum avoids starving any other RT processes at higher
  priorities already running on the system.
- **`libc::times(2)` for CPU accounting:** reads `struct tms` containing `tms_utime`
  (user CPU ticks) and `tms_stime` (kernel CPU ticks). Divided by `_SC_CLK_TCK` (usually
  100 Hz) and multiplied by 100 to yield centiseconds. This is cheaper than reading
  `/proc/self/stat` in a tight loop.
- **`sched_yield(2)`:** moves the calling thread to the back of the runqueue for its
  priority level. For `SCHED_FIFO`, this is the only cooperative yield mechanism; the
  thread would otherwise run indefinitely at the front of the runqueue.

**Crate usage:**

- `nix::sched::{CpuSet, sched_setaffinity}` — provides a safe `CpuSet` wrapper over the
  kernel's `cpu_set_t` bitmask. `CpuSet::set(n)` sets bit N; nix handles the
  `CPU_SET`/`CPU_ZERO` macro logic internally. `sched_setaffinity(Pid::from_raw(0), ...)`
  applies to the calling process.
- `nix::unistd::{fork, ForkResult, Pid, getpid}` — safe `fork(2)` wrapper; returns a
  typed `ForkResult` enum rather than a raw integer, eliminating the easy mistake of
  testing `pid > 0` vs `pid == 0` the wrong way.
- `rustix::process::{Resource, Rlimit, setrlimit}` — typed wrapper for
  `setrlimit(2)`; `Resource::Cpu` corresponds to `RLIMIT_CPU`. `Rlimit` has
  `current` (soft) and `maximum` (hard) as `Option<u64>`, where `None` means `RLIM_INFINITY`.
- `libc::times` — CPU accounting; not wrapped by rustix or nix.
- `libc::sysconf(_SC_CLK_TCK)` — queries the kernel tick frequency (jiffies per second);
  required to convert `tms_utime` / `tms_stime` from ticks to seconds.
- `libc::sched_get_priority_min` / `libc::sched_setscheduler` — not in nix 0.29's
  scheduling wrappers; used directly.
- `libc::sched_yield` — nix wraps `sched_yield` via `nix::sched::sched_yield`, but the
  direct libc call is used here for clarity in the tight CPU loop.
- `caps::has_cap` (dev-dependency, test only) — checks `CAP_SYS_NICE` in the effective
  set before attempting `SCHED_FIFO` in the test suite, so the test is correct on both
  privileged and unprivileged runners.

**Usage:**
```
demo_sched_fifo   # must run as root or with RLIMIT_RTPRIO set
```

---

### `t_sched_setaffinity` — [`src/bin/t_sched_setaffinity.rs`](src/bin/t_sched_setaffinity.rs)

**TLPI §35 supplementary** | C source: [`t_sched_setaffinity.c`](https://man7.org/tlpi/code/online/dist/procpri/t_sched_setaffinity.c.html)

Sets the CPU affinity mask for an arbitrary process from a hex bitmask argument. Bit N
set in the mask means the thread is allowed to run on logical CPU N.

The implementation converts the hex mask to a `CpuSet` by iterating over bits 0–63 and
calling `CpuSet::set(n)` for each set bit. nix's `CpuSet` corresponds to the kernel's
`cpu_set_t` (a fixed-size array of `unsigned long`s, sized for up to 1024 CPUs in glibc).

When `sched_setaffinity(2)` is applied to a PID other than the caller's, the kernel
checks that the caller has `CAP_SYS_NICE`; targeting one's own process requires no
privilege. If the process is currently running on a CPU that is no longer in the new mask,
the kernel migrates it immediately to an allowed CPU (or blocks it until one becomes
available, subject to load balancing).

**Crate usage:**

- `nix::sched::{CpuSet, sched_setaffinity}` — `CpuSet` wraps the `cpu_set_t` bitmask
  manipulated by the `CPU_SET(3)` macro family in C. `sched_setaffinity` calls the
  `sched_setaffinity(2)` syscall directly with the correct bitmask size.
- `nix::unistd::Pid` — typed PID to avoid passing a uid_t or gid_t accidentally.

**Usage:**
```
t_sched_setaffinity pid mask
    mask: hex bitmask, e.g. 0xe allows CPUs 1,2,3
```

---

### `t_sched_getaffinity` — [`src/bin/t_sched_getaffinity.rs`](src/bin/t_sched_getaffinity.rs)

**TLPI §35 supplementary** | C source: [`t_sched_getaffinity.c`](https://man7.org/tlpi/code/online/dist/procpri/t_sched_getaffinity.c.html)

Reads and prints the CPU affinity mask for a given PID. The program calls
`sched_getaffinity(2)` and then iterates over all possible CPU slots in the returned
`CpuSet`, printing only the CPUs whose bit is set.

`CpuSet::count()` returns the total number of CPU slots in the `cpu_set_t` structure
(which is kernel-version and glibc-size dependent, typically 1024). `cpuset.is_set(n)`
maps to the `CPU_ISSET(3)` macro, returning a bool. PID 0 queries the calling process.

**Crate usage:**

- `nix::sched::{CpuSet, sched_getaffinity}` — `sched_getaffinity` calls the syscall and
  returns a `CpuSet` by value. The nix wrapper hides the `cpusetsize` argument that the
  raw syscall requires (it must equal `sizeof(cpu_set_t)`; passing the wrong size causes
  `EINVAL`).
- `nix::unistd::Pid` — typed PID.

**Usage:**
```
t_sched_getaffinity pid
```

---

## Crate selection rationale

| API | Crate used | Reason |
|-----|-----------|--------|
| `setpriority` / `getpriority` | `rustix` | Full typed wrappers with `Pid`/`Uid` types; no need for libc constants |
| `sched_setaffinity` / `sched_getaffinity` | `nix` | `nix::sched::CpuSet` provides a safe `cpu_set_t` API; rustix does not expose affinity |
| `sched_setscheduler` / `sched_getscheduler` | `libc` | Not wrapped by nix 0.29 or rustix; use libc directly |
| `sched_getparam` | `libc` | Not wrapped by nix 0.29 or rustix |
| `sched_get_priority_min` | `libc` | Not wrapped by nix 0.29 or rustix |
| `sched_yield` | `libc` | Wrapped by `nix::sched::sched_yield` but libc used directly in the hot loop |
| `times(2)` / `sysconf` | `libc` | No rustix/nix wrapper for `times(2)` |
| `fork` | `nix` | `nix::unistd::fork` returns `ForkResult` enum, safer than raw libc |
| `setrlimit` | `rustix` | Typed `Resource` enum and `Rlimit` struct |

---

## Privilege requirements

| Binary | Privilege needed | Why |
|--------|-----------------|-----|
| `t_setpriority` | `CAP_SYS_NICE` to lower nice (increase priority) | Kernel enforces `RLIMIT_NICE` for non-root |
| `sched_set` to FIFO/RR | `CAP_SYS_NICE` or `RLIMIT_RTPRIO > 0` | Real-time policies can starve other processes |
| `demo_sched_fifo` | Same as `sched_set` to FIFO | Sets `SCHED_FIFO` on the process |
| `t_sched_setaffinity` (other PID) | `CAP_SYS_NICE` | Restricting another process's CPUs is a privileged operation |
| `t_sched_getaffinity` | None | Read-only; any process can read any other's affinity |

---

## Further reading

- TLPI §35 — *Process Priorities and Scheduling* (Michael Kerrisk, 2010).
- `sched(7)` man page — comprehensive overview of Linux scheduling policies.
- `sched_setscheduler(2)` — policy constants, priority ranges, `RLIMIT_RTPRIO`.
- `sched_setaffinity(2)` — `cpu_set_t` layout, migration semantics.
- `setpriority(2)` / `getpriority(2)` — nice-value semantics and `RLIMIT_NICE`.
- Kernel source `kernel/sched/fair.c` — CFS weight table (`sched_prio_to_weight[]`) and
  vruntime accounting.
