# vdso — Virtual Dynamic Shared Object (TLPI §3 supplement)

The vDSO (virtual dynamic shared object) is a small shared library the kernel automatically maps into every process's address space to accelerate certain syscalls that do not require kernel mode — avoiding the full context-switch cost of a real `syscall` instruction. On x86-64, `gettimeofday(2)`, `clock_gettime(2)`, and `getcpu(2)` are implemented entirely in userspace via vDSO-provided code that reads kernel-maintained data from a shared memory page, making them roughly 10–20× faster than a genuine syscall.

**How the vDSO works:** At boot the kernel builds a small ELF shared object (`linux-vdso.so.1`) containing userspace implementations of selected time-related syscalls. The dynamic linker resolves calls to `gettimeofday` and `clock_gettime` to these vDSO symbols automatically — the application code calls the libc wrapper as normal, and libc's implementation dispatches through the vDSO without ever entering kernel mode. The vDSO mapping can be observed in `/proc/self/maps` (look for the `[vdso]` line) and `/proc/self/smaps`.

**Which syscalls are accelerated:** On x86-64, the vDSO implements `clock_gettime(CLOCK_REALTIME)`, `clock_gettime(CLOCK_MONOTONIC)`, `gettimeofday`, and `getcpu`. The kernel keeps a userspace-readable `vvar` page adjacent to the vDSO mapping with the current time and cpu topology, which the vDSO code reads with ordinary load instructions.

**libc vs rustix:** Calls through `libc::gettimeofday` and `libc::clock_gettime` are resolved by the dynamic linker to the vDSO symbols and therefore never enter kernel mode. `rustix::time::clock_gettime`, on the other hand, issues the `clock_gettime` syscall directly (via the `syscall` instruction) and bypasses the vDSO — it is correct but measurably slower when called in a tight loop.

TLPI reference: Chapter 3 supplement / Appendix A. C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `gettimeofday` — [`src/bin/gettimeofday.rs`](src/bin/gettimeofday.rs)

**vDSO latency benchmark (Linux x86-64)**

Calls `gettimeofday(2)` in a tight loop (default one million iterations), measures the total wall-clock time with `std::time::Instant`, and reports the average per-call latency in nanoseconds. Because `libc::gettimeofday` resolves to the vDSO symbol, the entire loop runs without entering kernel mode, demonstrating the throughput advantage of the vDSO optimisation.

**Crate usage:**
- `libc::gettimeofday` — calls the glibc wrapper, which the dynamic linker resolves to the `linux-vdso.so.1` symbol; no `syscall` instruction is issued on x86-64
- `libc::timeval` — the `struct timeval { tv_sec, tv_usec }` layout required by `gettimeofday(2)`
- `anyhow` — top-level error propagation in `main()` / `run()`
- `std::time::Instant` — high-resolution wall-clock measurement of the benchmark loop (does not itself go through `gettimeofday`)

**Usage:**
```
gettimeofday [<iterations>]    (default: 1_000_000)
```

**Example output:**
```
gettimeofday: 1000000 calls in 6.123ms
  ≈ 6 ns/call (includes loop overhead)
Last result: 1714914732.483291 (seconds since epoch)
```
