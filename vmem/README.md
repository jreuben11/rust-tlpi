# vmem — Virtual Memory (TLPI §49–50)

This crate contains Rust ports of virtual-memory example programs from
*The Linux Programming Interface* (Kerrisk, 2010), covering memory-protection
changes (`mprotect(2)`), page locking (`mlock(2)` / `mlockall(2)`), kernel page-
reclaim hints (`madvise(MADV_DONTNEED)`), and the Linux 6.8 VMA-sealing syscall
(`mseal(2)`).

The primary syscall layer is [`rustix`](https://docs.rs/rustix) (`rustix::mm`),
with a thin `libc::syscall` shim for `mseal(2)` which is not yet wrapped by
rustix or nix 0.29.

TLPI reference: Chapters 49–50 (§49, §50).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
Book home page: <https://man7.org/tlpi/>

---

## Binaries

### `t_mprotect` — [`src/bin/t_mprotect.rs`](src/bin/t_mprotect.rs)

**TLPI §49.3** | C source: [`t_mprotect.c`](https://man7.org/tlpi/code/online/dist/vmem/t_mprotect.c.html)

Demonstrates `mprotect(2)`: changing the access permissions of an already-mapped
virtual memory region at runtime.

**What it shows:**

1. An anonymous private page is mapped read-only with `mmap(2)`.  The kernel
   zero-fills the page on first access; a write would immediately deliver
   `SIGSEGV`.
2. `mprotect(PROT_READ | PROT_WRITE)` upgrades the protection.  The kernel
   updates the page-table entry for the VMA; subsequent writes no longer fault.
3. The page is unmapped with `munmap(2)`.

**Use cases illustrated in the doc-comment:**

- **Guard pages**: map a page `PROT_NONE` to detect buffer over/underflows
  (kernel delivers `SIGSEGV` on any access).
- **JIT W^X discipline**: map `PROT_READ|PROT_WRITE`, write machine code, then
  downgrade to `PROT_READ|PROT_EXEC` — the kernel enforces write-xor-execute.
- **Copy-on-write simulation**: downgrade to `PROT_READ`, handle `SIGSEGV`,
  copy the page, upgrade back.

**Crate usage:**

| Symbol | Source | Kernel-level meaning |
|---|---|---|
| `rustix::mm::mmap_anonymous` | `rustix` | `mmap(2)` with `MAP_ANONYMOUS | MAP_PRIVATE`; no fd required |
| `rustix::mm::mprotect` | `rustix` | `mprotect(2)`; region must be page-aligned |
| `rustix::mm::munmap` | `rustix` | `munmap(2)`; releases virtual address range |
| `rustix::mm::ProtFlags` | `rustix` | Typed bitflags for `PROT_READ`, `PROT_WRITE`, `PROT_EXEC`, `PROT_NONE` |
| `rustix::mm::MprotectFlags` | `rustix` | Same set of flags, typed for `mprotect` call site |
| `rustix::mm::MapFlags` | `rustix` | `MAP_PRIVATE`, `MAP_SHARED`, `MAP_FIXED`, … |
| `rustix::param::page_size` | `rustix` | Cached result of `sysconf(_SC_PAGESIZE)` |

---

### `memlock` — [`src/bin/memlock.rs`](src/bin/memlock.rs)

**TLPI §50.2** | C source: [`memlock.c`](https://man7.org/tlpi/code/online/dist/vmem/memlock.c.html)

Demonstrates `mlock(2)`, `munlock(2)`, and `mlockall(2)`: pinning pages in
physical RAM so they cannot be swapped out by the kernel.

**What it shows:**

1. An anonymous private mapping of a configurable size (default: one page) is
   created with `mmap(2)`.
2. `mlock(2)` pins those pages in RAM.  The kernel increments the process's
   locked-memory accounting against `RLIMIT_MEMLOCK`.  Unprivileged callers are
   limited to `RLIMIT_MEMLOCK` bytes total; `CAP_IPC_LOCK` removes the limit.
3. The pages are touched (`slice.fill(1)`) to prove they are accessible.
4. `munlock(2)` releases the pin; the kernel is free to swap the pages again.
5. `mlockall(MCL_CURRENT)` attempts to lock all currently mapped pages.  On a
   system without `CAP_IPC_LOCK` this returns `EPERM`; the binary handles both
   outcomes gracefully.
6. `MlockFlags::ONFAULT` (Linux ≥ 4.4) is referenced at compile time to verify
   the flag exists — this flag defers faulting pages in until first access, then
   locks them, avoiding the up-front cost of touching every page immediately.

**Usage:**

```
memlock [num-bytes]
```

**Crate usage:**

| Symbol | Source | Kernel-level meaning |
|---|---|---|
| `rustix::mm::mlock` | `rustix` | `mlock(2)`; pins addr..addr+len in RAM |
| `rustix::mm::munlock` | `rustix` | `munlock(2)`; releases the pin |
| `rustix::mm::mlockall` | `rustix` | `mlockall(2)`; lock all current/future pages |
| `rustix::mm::munlockall` | `rustix` | `munlockall(2)`; release all locked pages |
| `rustix::mm::MlockFlags` | `rustix` | Typed flags: `CURRENT`, `FUTURE`, `ONFAULT` (Linux 4.4+) |
| `rustix::mm::MlockAllFlags` | `rustix` | Typed flags for `mlockall`: `CURRENT`, `FUTURE` |
| `rustix::mm::mmap_anonymous` | `rustix` | `mmap(2)` with `MAP_ANONYMOUS | MAP_PRIVATE` |
| `rustix::mm::munmap` | `rustix` | `munmap(2)` |
| `rustix::param::page_size` | `rustix` | Default allocation unit when no size is given |

---

### `madvise_dontneed` — [`src/bin/madvise_dontneed.rs`](src/bin/madvise_dontneed.rs)

**TLPI §49.6** | C source: [`madvise_dontneed.c`](https://man7.org/tlpi/code/online/dist/vmem/madvise_dontneed.c.html)

Demonstrates `madvise(MADV_DONTNEED)`: advising the kernel to reclaim physical
pages backing a virtual address range, immediately returning zeros on next access.

**What it shows:**

1. An anonymous private page is mapped read-write.
2. Byte 0 is set to `0xAB`, confirming the page is faulted in and dirty.
3. `madvise(addr, page_size, MADV_DONTNEED)` is called.
4. The *next read* of byte 0 returns `0x00` — the kernel released the physical
   page and serves a fresh zero-filled page on the subsequent fault.

**Linux-specific behaviour (differs from POSIX):**

On Linux, `MADV_DONTNEED` releases the physical pages *immediately* and
unconditionally (unlike some BSDs where the hint may be ignored).  The virtual
address range remains mapped and accessible — the mapping itself is not removed.
This is how `free(3)` in glibc releases large `mmap`-backed allocations back to
the OS: the virtual range stays registered but no physical pages back it until the
next access.

**Crate usage:**

| Symbol | Source | Kernel-level meaning |
|---|---|---|
| `rustix::mm::madvise` | `rustix` | `madvise(2)`; delivers usage hint to VM subsystem |
| `rustix::mm::Advice::LinuxDontNeed` | `rustix` | `MADV_DONTNEED`; release physical pages immediately; next access gets zeros |
| `rustix::mm::mmap_anonymous` | `rustix` | `mmap(2)` with `MAP_ANONYMOUS | MAP_PRIVATE` |
| `rustix::mm::munmap` | `rustix` | `munmap(2)` |
| `rustix::mm::ProtFlags` | `rustix` | `PROT_READ | PROT_WRITE` for the initial mapping |
| `rustix::param::page_size` | `rustix` | Page-granularity requirement for `madvise` |

**Other `madvise` advice values** (not demonstrated here but described in §49.6):

| `Advice` variant | `madvise` constant | Meaning |
|---|---|---|
| `Advice::Sequential` | `MADV_SEQUENTIAL` | Prefetch aggressively; expect sequential access |
| `Advice::WillNeed` | `MADV_WILLNEED` | Read-ahead the pages; expect access soon |
| `Advice::Random` | `MADV_RANDOM` | Disable read-ahead; expect random access |
| `Advice::LinuxFree` | `MADV_FREE` | Pages may be reclaimed lazily; contents undefined after reclaim (Linux 4.5+) |
| `Advice::LinuxHugepage` | `MADV_HUGEPAGE` | Promote the range to transparent huge pages |
| `Advice::LinuxNoHugepage` | `MADV_NOHUGEPAGE` | Prevent THP promotion for the range |

---

### `mseal` — [`src/bin/mseal.rs`](src/bin/mseal.rs)

**TLPI §49 (supplement)** | C source: N/A — Linux 6.8+ extension

Demonstrates `mseal(2)` (Linux 6.8+): permanently sealing a VMA so that its
protection and mapping attributes can never be changed, even by root.

**What it shows:**

1. Kernel availability is probed at runtime by calling `mseal` on a throwaway
   mapping.  If the kernel returns `ENOSYS` the binary exits gracefully — this
   allows the test suite to pass on kernels older than 6.8.
2. A fresh anonymous read-write page is allocated with `mmap(2)`.
3. Byte 0 is set to `0xAB` (data survives the seal — sealing does not change
   current permissions or content).
4. `mseal(addr, page_size)` is called via `libc::syscall(SYS_mseal, ...)`.
5. `mprotect(addr, page_size, PROT_READ)` is attempted and **must fail with
   `EPERM`** — the seal is irreversible even for the owning process.
6. Byte 0 is still readable (`0xAB`) — the seal freezes the existing protections
   in place rather than downgrading them.

**Security motivation:**

Unlike `mprotect(PROT_NONE)`, which can be reversed, `mseal` is permanent within
the process lifetime.  It prevents exploitation techniques that rely on
`mprotect` gadgets (e.g., using a write primitive to upgrade a page to
`PROT_EXEC` and then jump into shellcode).  Typical targets: a JIT engine's code
segment after compilation, read-only constant data pages, or the GOT/PLT after
full relro.

**Why `libc::syscall` instead of rustix/nix:**

`mseal(2)` was merged in Linux 6.8 (March 2024).  Neither rustix nor nix 0.29
wraps it yet.  A minimal inline wrapper calls `libc::syscall(libc::SYS_mseal,
addr, len, 0u64)` directly, with the return value checked against `0` (success)
and `std::io::Error::last_os_error()` on failure.

**Crate usage:**

| Symbol | Source | Kernel-level meaning |
|---|---|---|
| `libc::syscall(libc::SYS_mseal, ...)` | `libc` | `mseal(2)` — no rustix/nix wrapper; direct syscall via glibc |
| `libc::mmap` / `libc::munmap` | `libc` | Used for the probe mapping; avoids mixing rustix and libc pointer types for the probe block |
| `libc::mprotect` | `libc` | Post-seal attempt to change protection; expected to return `EPERM` |
| `libc::sysconf(libc::_SC_PAGESIZE)` | `libc` | Query system page size (probe block predates rustix setup) |
| `libc::EPERM` | `libc` | Errno value confirming the seal was enforced |

---

## Integration tests (`tests/integration.rs`)

| Test function | Binary under test | What it asserts |
|---|---|---|
| `test_t_mprotect_upgrades_permissions` | `t_mprotect` | Process exits 0; stdout contains `"wrote 42"` |
| `test_memlock_locks_and_unlocks` | `memlock` | Process exits 0; stdout contains `"mlock"` and `"munlock"` |
| `test_mseal_prevents_mprotect` | `mseal` | Process exits 0; on kernels ≥ 6.8: `"mseal succeeded"`, `"mprotect after seal returned error"`, `"mseal demo complete"`; on older kernels the test skips gracefully |
| `test_madvise_dontneed_zeroes_page` | `madvise_dontneed` | Process exits 0; stdout contains `"0xab"` (before) and `"0x00"` (after) |

---

## Dependencies

| Crate | Role |
|---|---|
| `rustix` (`rustix::mm`, `rustix::param`) | Safe wrappers for `mmap`, `mprotect`, `mlock`, `mlockall`, `madvise`, `munmap` |
| `libc` | `mseal(2)` syscall shim (Linux 6.8+, not yet in rustix/nix) |
| `nix` | Available but unused in current binaries |
| `anyhow` | Error propagation in `main()` |
| `tempfile` | Dev-dependency for integration tests |
