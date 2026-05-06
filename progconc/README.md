# progconc — Syscall Overhead Benchmarking (TLPI §3 supplementary)

Intro: `getppid(2)` loop benchmark — measures the round-trip latency of a minimal Linux
syscall. Every syscall crosses the user→kernel boundary via a `syscall` instruction
(x86-64), incurring a privilege-level switch, argument marshalling, and potential Spectre
mitigations (IBRS/STIBP/SSBD). `getppid(2)` is ideal as a proxy because it does almost no
kernel work — it reads one field from the task struct — isolating raw mode-switch cost.
Typical amortised cost: 80–300 ns per call depending on hardware and kernel mitigations.

TLPI reference: §3 (supplementary). C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `syscall_speed` — [`src/bin/syscall_speed.rs`](src/bin/syscall_speed.rs)

**TLPI §3 supplementary** | C source: [`syscall_speed.c`](https://man7.org/tlpi/code/online/dist/progconc/syscall_speed.c.html)

Calls `getppid(2)` in a tight loop the specified number of times (default 10,000,000) to
measure raw syscall overhead. `getppid` is chosen over other syscalls because it has no
side effects, always succeeds without any blocking, and performs minimal kernel work
(one `task_struct` field read), making it the closest available proxy for pure
user→kernel→user transition cost. Dividing total wall time by the iteration count gives
the amortised per-syscall latency. Run under `time(1)` to capture elapsed wall clock time.

The loop assigns the result to `_` to prevent the compiler from hoisting the call out of
the loop as dead code, while still avoiding any observable side effect.

**Usage:** `time syscall_speed [num-calls]`

```
syscall_speed          # runs 10,000,000 iterations (default)
syscall_speed 1000000  # custom iteration count
```

**Crate usage:**
- `rustix::process::getppid()` — preferred over `libc::getppid()` per workspace crate
  priority (rustix provides a safe, zero-cost wrapper with typed return; no FFI boilerplate
  needed for a pure measurement loop)
