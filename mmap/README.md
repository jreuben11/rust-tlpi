# mmap — Memory-Mapped Files (TLPI §49)

`mmap(2)` maps a file or anonymous memory directly into the process's virtual address space,
creating a `vm_area_struct` (VMA) in the kernel. Pages are populated on demand via page faults
rather than upfront I/O. The key distinction is between `MAP_SHARED` (writes go directly into
the page cache and are visible to other processes mapping the same file; the kernel's writeback
machinery eventually flushes dirty pages to disk) and `MAP_PRIVATE` (writes trigger
copy-on-write: a private physical page is forked from the shared page-cache page, leaving the
underlying file unchanged). `MAP_ANONYMOUS` obtains zero-filled pages from the kernel's
anonymous page allocator without requiring a backing file. `mprotect(2)` adjusts per-VMA
page-table permission bits (`PROT_READ`, `PROT_WRITE`, `PROT_EXEC`); `msync(2)` forces dirty
pages from a `MAP_SHARED` mapping to disk (`MS_SYNC` blocks, `MS_ASYNC` schedules); and
`mlock(2)`/`munlock(2)` wire pages into RAM preventing eviction (subject to `RLIMIT_MEMLOCK`).
These three calls are demonstrated in the companion `vmem/` crate rather than here. Accessing a
page beyond the file's actual size delivers `SIGBUS` rather than `SIGSEGV`; `ftruncate(2)` must
extend the file to at least the mapped length before the mapping is used for writes.

TLPI reference: Chapter 49 (§49).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
Book home: <https://man7.org/tlpi/>

---

## Binaries

### `t_mmap` — [`src/bin/t_mmap.rs`](src/bin/t_mmap.rs)

**TLPI §49.2** | C source: [`mmap/t_mmap.c`](https://man7.org/tlpi/code/online/dist/mmap/mmap/t_mmap.c.html)

Core `mmap(2)` mechanics: `MAP_SHARED`/`MAP_PRIVATE` and `PROT_READ | PROT_WRITE`. Opens or
creates a file at the given path, extends it to `length` bytes with `ftruncate(2)`, then maps
it `MAP_SHARED`. With the optional `r` argument the program reads the first 16 bytes through
the mapping (each read triggers a page fault that loads the corresponding page-cache page);
with `w` it fills the entire mapping with `'Z'` bytes (each write marks the pages dirty; the
kernel's writeback flushes them to disk on `munmap` or later). Demonstrates that `mmap` does
not itself resize the file — any page beyond the actual file length would cause `SIGBUS`.

**Crate usage:**
- `rustix::fs::open` — opens/creates the file with `O_RDWR | O_CREAT`.
- `rustix::fs::ftruncate` — extends the file to `length` bytes so all mapped pages are within
  the file's extent; accessing beyond EOF via a `MAP_SHARED` mapping delivers `SIGBUS`.
- `rustix::mm::mmap` — creates the `vm_area_struct` with `MAP_SHARED | PROT_READ | PROT_WRITE`;
  the kernel sets up page-table entries on demand as page faults fire.
- `rustix::mm::munmap` — tears down the VMA; flushes any dirty `MAP_SHARED` pages back to the
  file before the mapping is removed.

**Usage:**
```
t_mmap file length [r|w]
```

---

### `mmcat` — [`src/bin/mmcat.rs`](src/bin/mmcat.rs)

**TLPI §49.4** | C source: [`mmap/mmcat.c`](https://man7.org/tlpi/code/online/dist/mmap/mmap/mmcat.c.html)

Implements `cat(1)` using `mmap(2)` plus a single `write(2)` rather than a `read`/`write` loop.
The file is mapped `MAP_PRIVATE | PROT_READ`: the `MAP_PRIVATE` flag means any speculative
kernel read-ahead that triggers copy-on-write cannot corrupt the file, and `PROT_READ` means any
accidental write to the mapped region is caught as `SIGSEGV` before it propagates. The kernel
pages in file data on demand as `write(2)` scans the slice. For large files this eliminates
the user-space bounce buffer that a `read(2)` loop requires: data is copied from the mapped
user-space address directly, without a separate kernel-to-user-space `read` copy first.

**Crate usage:**
- `rustix::fs::open` — opens the file read-only.
- `rustix::fs::stat` — obtains `st_size` to determine the mapping length; skips zero-length
  files (the kernel rejects `mmap` with `EINVAL` for a zero-length range).
- `rustix::mm::mmap` — maps the file `MAP_PRIVATE | PROT_READ`; the kernel creates a VMA
  pointing into the page cache but marks it read-only and copy-on-write.
- `rustix::io::write` — streams the mapped slice to stdout; each page fault during `write`
  pulls the relevant page-cache page into the TLB.
- `rustix::mm::munmap` — unmaps the region immediately after `write` to release virtual address
  space before processing the next file argument.

**Usage:**
```
mmcat file...
```

---

### `mmcopy` — [`src/bin/mmcopy.rs`](src/bin/mmcopy.rs)

**TLPI §49.4** | C source: [`mmap/mmcopy.c`](https://man7.org/tlpi/code/online/dist/mmap/mmap/mmcopy.c.html)

Copies a file using two `mmap` regions — no `read(2)` or `write(2)` loop. The source is mapped
`MAP_PRIVATE | PROT_READ` (reads-only; any CoW copy stays private). The destination is mapped
`MAP_SHARED | PROT_READ | PROT_WRITE` (writes go directly into the page cache and are eventually
written back to the destination file). A single `copy_from_slice` (equivalent to `memcpy`)
copies all data in user space through the two VMA windows. `ftruncate(2)` must pre-extend the
destination file to exactly the source length before mapping, because `mmap(2)` cannot extend
a file — accessing any mapped page beyond the current EOF would deliver `SIGBUS`. The kernel
flushes dirty pages from the shared destination mapping to disk during `munmap`.

**Crate usage:**
- `rustix::fs::open` — opens the source `O_RDONLY` and the destination `O_RDWR | O_CREAT | O_TRUNC`.
- `rustix::fs::stat` — reads `st_size` from the source to set the mapping and `ftruncate` length.
- `rustix::fs::ftruncate` — extends the destination file to the source length; without this,
  any access to the `MAP_SHARED` mapping past the current file end delivers `SIGBUS`.
- `rustix::mm::mmap` (×2) — one `MAP_PRIVATE` VMA for the source (page-cache, read-only) and
  one `MAP_SHARED` VMA for the destination (dirty pages written back via kernel writeback).
- `rustix::mm::munmap` (×2) — unmaps both regions; the `MAP_SHARED` unmap implicitly triggers
  a `msync`-like flush of dirty pages back to the destination file.

**Usage:**
```
mmcopy src dst
```

---

### `anon_mmap` — [`src/bin/anon_mmap.rs`](src/bin/anon_mmap.rs)

**TLPI §49.7** | C source: [`mmap/anon_mmap.c`](https://man7.org/tlpi/code/online/dist/mmap/mmap/anon_mmap.c.html)

Demonstrates `MAP_ANONYMOUS | MAP_SHARED` as the simplest inter-process shared-memory
mechanism — no `shm_open`, no `shmget`, no file descriptor involved. `mmap_anonymous` calls
`mmap(NULL, len, prot, MAP_SHARED | MAP_ANONYMOUS, -1, 0)`. The kernel allocates zero-filled
pages from anonymous memory backed by swap (if needed). When `fork(2)` runs, the child
inherits the parent's page-table entries pointing at the same physical pages; because the
mapping is `MAP_SHARED`, writes from either process are immediately visible to the other —
there is no copy-on-write indirection. The parent waits for the child via `waitpid` before
reading the value the child wrote, ensuring a happens-before ordering.

The child calls `libc::_exit(0)` rather than returning from `main`: this is essential after
`fork` to skip `atexit` handlers, C++ destructors, and Rust's allocator/stdio cleanup, which
would otherwise run in both parent and child and can cause double-free panics or garbled output.

**Crate usage:**
- `rustix::mm::mmap_anonymous` — convenience wrapper for `mmap(MAP_ANONYMOUS)`; the kernel
  allocates zero pages from the anonymous page pool rather than the page cache. `MAP_SHARED`
  causes both processes to share the same physical frame after `fork`.
- `rustix::runtime::kernel_fork` — raw `fork(2)` syscall; returns `Fork::ParentOf(pid)` or
  `Fork::Child(pid)` to dispatch cleanly with `match`.
- `rustix::process::waitpid` — blocks the parent until the child exits, ensuring the child's
  write is visible before the parent reads.
- `rustix::mm::munmap` — releases the anonymous VMA after IPC is complete.

**Usage:**
```
anon_mmap
```

---

### `t_remap_file_pages` — [`src/bin/t_remap_file_pages.rs`](src/bin/t_remap_file_pages.rs)

**TLPI §49 (supplement)** | C source: [`mmap/t_remap_file_pages.c`](https://man7.org/tlpi/code/online/dist/mmap/mmap/t_remap_file_pages.c.html)

Demonstrates `remap_file_pages(2)`, which performs non-linear file mappings: individual
virtual pages within a `MAP_SHARED` mapping can be redirected to arbitrary file page offsets
purely via kernel page-table manipulation — no data is copied. The program creates a
3-page temporary file with pages filled `'a'`, `'b'`, `'c'`, maps it `MAP_SHARED`, then
calls `remap_file_pages` twice to swap virtual page 0 to file page 2 (`'c'`) and virtual
page 2 to file page 0 (`'a'`), producing the virtual order `c-b-a`. The rearrangement is
verified by reading the first byte of each virtual page.

`remap_file_pages(2)` is soft-deprecated since Linux 3.16: its functionality is fully covered
by calling `mmap(2)` multiple times with different `offset` arguments over overlapping or
adjacent virtual address ranges. The kernel internally converts `remap_file_pages` VMAs into
the equivalent individual-offset VMAs on kernels ≥ 3.16, incurring the same overhead.

**Crate usage:**
- `libc::mmap` / `libc::munmap` — used directly because the non-linear `remap_file_pages`
  workflow requires the raw fd from `std::fs::File::as_raw_fd()`; mixing `rustix` fd types
  with the libc mmap is avoided by using libc throughout this binary.
- `libc::remap_file_pages` — kernel syscall that rewrites the PTEs within an existing
  `MAP_SHARED` VMA to point to a different file page offset; the virtual address range and
  the physical file page it maps are decoupled.
- `libc::sysconf(_SC_PAGESIZE)` — retrieves the system page size at runtime; all offsets
  and lengths must be page-aligned for `remap_file_pages`.

**Usage:**
```
t_remap_file_pages [file]
```

---

### `memfd_secret` — [`src/bin/memfd_secret.rs`](src/bin/memfd_secret.rs)

**TLPI §49 (supplement)** | Linux 5.14+ | C source: *(new, no TLPI C listing)*

Demonstrates `memfd_secret(2)`, which allocates a memory region that the kernel itself cannot
read. On x86-64, the pages are removed from the kernel's linear direct-map (`physmap`), so
even a kernel-mode attacker with access to `/dev/mem` or a speculative-execution side channel
cannot read the contents. The mapping is visible only in the calling process's user-space page
tables. This is the strongest in-process memory isolation available without hardware enclaves
(SGX/TrustZone) and is intended for key material, password buffers, and cryptographic state.

The workflow requires three steps before the pages can be accessed:
1. `memfd_secret(0)` — creates an anonymous fd backed by secret memory.
2. `ftruncate(fd, size)` — sets the region size; the fd starts at length 0.
3. `mmap(NULL, size, PROT_READ|PROT_WRITE, MAP_SHARED, fd, 0)` — maps the secret pages.

The program writes a key string, reads it back to verify integrity, zeroes the buffer
explicitly before `munmap` (best practice for secrets — ensures the data is erased before
the pages are returned to the kernel), then unmaps and closes the fd.

**Crate usage:**
- `libc::syscall(libc::SYS_memfd_secret, 0u32)` — raw syscall; `memfd_secret(2)` is Linux
  5.14+ and is not wrapped by `rustix` or `nix 0.29`.
- `libc::ftruncate` — extends the secret fd to the desired size before `mmap`; the kernel
  requires this because the fd starts at size 0.
- `libc::mmap` / `libc::munmap` — maps and unmaps the secret region; `rustix::mm::mmap`
  could also be used here, but the fd originates from a raw `libc::syscall` return value.
- `std::ptr::write_bytes` — explicit zeroing of the secret buffer before unmap (ensures
  the sensitive data is cleared from RAM before the pages are released).

**Usage:**
```
memfd_secret
```

---

## Kernel concepts quick reference

| Concept | Kernel mechanism | Relevant binaries |
|---|---|---|
| VMA creation | `mmap_region()` allocates a `vm_area_struct`; PTEs are not populated yet | all |
| Demand paging | First access to a mapped page triggers a page fault; kernel fills from page cache or zero page | all |
| `MAP_SHARED` writeback | Writes mark pages dirty in the page cache; `pdflush`/`writeback` threads or `munmap`/`msync` flush to disk | `t_mmap`, `mmcopy` |
| `MAP_PRIVATE` CoW | First write to a shared page-cache page allocates a new anonymous page; original page-cache page is unchanged | `mmcat`, `mmcopy` (src) |
| `MAP_ANONYMOUS` | Pages come from the anonymous page allocator (swap-backed), not the page cache; initialised to zero | `anon_mmap` |
| `SIGBUS` on EOF | Accessing a mapped page past the file's actual size delivers `SIGBUS` (not `SIGSEGV`); `ftruncate` prevents this | `t_mmap`, `mmcopy` |
| Non-linear mapping | `remap_file_pages` rewrites individual PTEs inside a VMA to point to arbitrary file offsets | `t_remap_file_pages` |
| Secret memory | `memfd_secret` removes pages from the kernel direct-map; only the calling process's user PTEs can access them | `memfd_secret` |
