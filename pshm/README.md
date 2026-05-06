# pshm — POSIX Shared Memory (TLPI §54)

POSIX shared memory (`shm_open(3)` / `shm_unlink(3)`) provides named shared memory objects
backed by `tmpfs` (mounted at `/dev/shm` on Linux).  A freshly created object has zero size;
`ftruncate(2)` sets the usable size.  `mmap(2)` with `MAP_SHARED` maps the object into the
process address space so multiple processes can share the same physical pages.  The kernel
name persists across process exits until `shm_unlink(3)` is called; even after unlinking,
existing mappings remain valid until every `munmap(2)` releases them.

TLPI reference: Chapter 54 (§54).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI home: https://man7.org/tlpi/

---

## Binaries

### `pshm_create` — [`src/bin/pshm_create.rs`](src/bin/pshm_create.rs)
**TLPI §54.2** | C source: [`pshm_create.c`](https://man7.org/tlpi/code/online/dist/pshm/pshm_create.c.html)

Creates (or opens) a POSIX shared memory object, sets its size with `ftruncate`, maps it,
then immediately unmaps.  The object persists in `/dev/shm` after the process exits.
Command-line flags `-c`/`-x` select `O_CREAT`/`O_EXCL`; an optional octal permissions
argument overrides the default `0600`.

**Usage:** `pshm_create [-cx] /shm-name size [octal-perms]`

**Crate usage:**
- `rustix::shm::open(name, flags, mode)` — calls `shm_open(3)` via the kernel's
  `openat(2)` on `/dev/shm/<name>`.  Returns a typed `OwnedFd`; the kernel increments the
  reference count on the underlying tmpfs inode.
- `rustix::shm::OFlags` — **IMPORTANT: distinct from `rustix::fs::OFlags`**; `shm::open`
  accepts only `rustix::shm::OFlags`.  Using `rustix::fs::OFlags` is a compile-time type
  error.  Flags used here: `RDWR`, `CREATE`, `EXCL`.
- `rustix::fs::Mode` — permission bits (e.g. `Mode::RUSR | Mode::WUSR`); also used when
  parsing the optional octal argument via `Mode::from_bits_truncate`.
- `rustix::fs::ftruncate(&fd, size)` — sets the object size; must be called before `mmap`
  because a zero-size mapping returns `EINVAL`.
- `rustix::mm::mmap(null, size, PROT_READ|PROT_WRITE, MAP_SHARED, &fd, 0)` — maps the
  entire object.  `MAP_SHARED` means writes are immediately visible to all other mappings of
  the same object.
- `rustix::mm::munmap(addr, size)` — releases the virtual address range; the underlying
  tmpfs pages remain allocated until the object is unlinked and all mappings are gone.

**Safety invariants:**
Both `mmap` and `munmap` calls are `unsafe`.  Each carries an inline `// SAFETY:` comment
confirming that `fd` is a valid shm file descriptor, `addr` came from the preceding `mmap`
call, and `size` matches in both calls.

---

### `pshm_write` — [`src/bin/pshm_write.rs`](src/bin/pshm_write.rs)
**TLPI §54.2** | C source: [`pshm_write.c`](https://man7.org/tlpi/code/online/dist/pshm/pshm_write.c.html)

Opens an existing shared memory object, resizes it to exactly fit the supplied string,
maps it writable, copies the bytes in with `ptr::copy_nonoverlapping`, then unmaps.
Because the object is `MAP_SHARED`, the data is immediately visible to any other process
that maps the same object.

**Usage:** `pshm_write /shm-name string`

**Crate usage:**
- `rustix::shm::open(name, OFlags::RDWR, Mode::empty())` — opens without creating; `mode`
  is ignored when no `O_CREAT`, so `Mode::empty()` is passed.
- `rustix::fs::ftruncate(&fd, len)` — resizes the object to the string length; this is safe
  to call on an already-sized object (it truncates or extends as needed).
- `rustix::mm::mmap(..., ProtFlags::READ | ProtFlags::WRITE, MapFlags::SHARED, &fd, 0)` —
  writable `MAP_SHARED` mapping; writes go directly to the tmpfs page cache.
- `std::ptr::copy_nonoverlapping(src, dst, len)` — writes the string bytes into the
  mapped region; the `unsafe` block is guarded by the preceding `mmap` success.
- `rustix::mm::munmap(addr, len)` — unmaps after the write; `MAP_SHARED` means the kernel
  already flushed changes to the page cache before `munmap` returns.

---

### `pshm_read` — [`src/bin/pshm_read.rs`](src/bin/pshm_read.rs)
**TLPI §54.2** | C source: [`pshm_read.c`](https://man7.org/tlpi/code/online/dist/pshm/pshm_read.c.html)

Opens an existing shared memory object read-only, discovers its current size via
`fstat(2)`, maps it with `PROT_READ | MAP_SHARED`, writes the raw bytes to stdout, then
unmaps.  No hardcoded size is needed because the writer communicates the data length
implicitly through `ftruncate`.

**Usage:** `pshm_read /shm-name`

**Crate usage:**
- `rustix::shm::open(name, OFlags::RDONLY, Mode::empty())` — read-only open; the kernel
  enforces that the mapping below must also be `PROT_READ` only (a `PROT_WRITE` mapping on
  an `O_RDONLY` fd returns `EACCES`).
- `rustix::fs::fstat(&fd)` — retrieves the `stat` struct for the shm object; `st_size`
  holds the value last set by `ftruncate`, giving the exact number of valid bytes.
- `rustix::mm::mmap(..., ProtFlags::READ, MapFlags::SHARED, &fd, 0)` — read-only
  `MAP_SHARED` mapping; the kernel maps the same physical pages the writer used, so no
  copying between processes occurs at the kernel level.
- `std::slice::from_raw_parts(addr.cast::<u8>(), size)` — constructs a `&[u8]` view over
  the mapped region; the `unsafe` block is justified by `mmap` having returned a valid
  pointer for exactly `size` bytes.
- `std::io::stdout().write_all(slice)` — flushes all bytes to stdout in one call.
- `rustix::mm::munmap(addr, size)` — releases the mapping; the object itself is unaffected.

---

### `pshm_unlink` — [`src/bin/pshm_unlink.rs`](src/bin/pshm_unlink.rs)
**TLPI §54.2** | C source: [`pshm_unlink.c`](https://man7.org/tlpi/code/online/dist/pshm/pshm_unlink.c.html)

Removes a named shared memory object from the filesystem namespace by calling
`shm_unlink(3)`.  Mirrors `unlink(2)` semantics: the name disappears immediately, but any
process that already has the object mapped continues to access the same memory pages until
it calls `munmap`.  The physical memory is freed only when the last mapping is destroyed.

**Usage:** `pshm_unlink /shm-name`

**Crate usage:**
- `rustix::shm::unlink(name)` — calls `shm_unlink(3)`, which translates to `unlinkat(2)`
  on the `/dev/shm` directory.  Returns `ENOENT` if the name does not exist.

No `unsafe` code: `shm_unlink` takes only a name string; no pointers or mappings are
involved.

---

## Lifecycle overview

```
pshm_create -c /myshm 4096    # shm_open(O_CREAT|O_RDWR) + ftruncate(4096) + mmap/munmap
pshm_write  /myshm "hello"    # shm_open(O_RDWR) + ftruncate(5) + mmap(PROT_WRITE) + copy + munmap
pshm_read   /myshm            # shm_open(O_RDONLY) + fstat + mmap(PROT_READ) + write(stdout) + munmap
pshm_unlink /myshm            # shm_unlink — name gone; existing mappings still live
```

The object is visible as `/dev/shm/myshm` (without the leading `/` in the path) between
`pshm_create` and `pshm_unlink`.

---

## Key design notes

### `rustix::shm::OFlags` vs `rustix::fs::OFlags`

`rustix` exposes two separate `OFlags` types:

| Type | Used with |
|---|---|
| `rustix::shm::OFlags` | `rustix::shm::open` |
| `rustix::fs::OFlags` | `rustix::fs::open`, `openat`, etc. |

They are not interchangeable.  Passing `rustix::fs::OFlags` to `rustix::shm::open` is a
compile-time type error.  All four binaries import `rustix::shm::OFlags` explicitly.

### `ftruncate` before `mmap`

A newly created shared memory object has `st_size == 0`.  Calling `mmap` on a zero-size
object returns `EINVAL`.  `ftruncate` must be called first to establish the size.
`pshm_write` also re-runs `ftruncate` to resize the object to exactly the string length
before mapping, which is safe — the kernel adjusts the tmpfs inode size atomically.

### `MAP_SHARED` page-cache sharing

`MAP_SHARED` maps the kernel's page-cache pages directly into the calling process's address
space.  Writes from one process appear in all other `MAP_SHARED` mappings of the same
object without any explicit `msync` call (though `msync` can be used to force writeback to
the underlying file if needed for durability — not applicable for pure IPC over tmpfs).

### Unlink-then-persist semantics

After `shm_unlink`, the name is gone from `/dev/shm`, but the tmpfs inode reference count
is still non-zero for any process holding an `mmap`.  This mirrors hard-link / `unlink`
semantics for regular files.  The memory is reclaimed only when the last mapping is
released via `munmap` or process exit.

### `unsafe` discipline

Every `mmap`, `munmap`, `copy_nonoverlapping`, and `slice::from_raw_parts` call is wrapped
in an `unsafe {}` block with an immediately preceding `// SAFETY:` comment documenting
the invariants that make the operation sound (valid fd, pointer provenance, size matching).
No bare `unwrap()` or `expect()` appears in the non-test code paths; all errors propagate
via `?` through `anyhow::Result`.
