# svshm — System V Shared Memory (TLPI §48)

`shmget(2)` creates or opens a shared memory segment identified by an IPC key.
`shmat(2)` attaches the segment into the calling process's virtual address space,
returning a `*mut c_void` that the caller casts to a typed pointer.
`shmdt(2)` removes the mapping from that process; the segment itself persists in
the kernel until `shmctl(IPC_RMID)` is called, and even then the memory is not
freed until the last attached process calls `shmdt(2)` (deferred deletion semantics).

SysV shared memory differs from `mmap(MAP_SHARED)` in that it uses an integer IPC
key namespace rather than filesystem paths and survives reboots only until shutdown.
It predates POSIX shared memory (`shm_open`) and is still widely used in legacy
infrastructure.  The entire SysV IPC suite (`ftok`, `shmget`/`shmat`/`shmdt`/`shmctl`,
`semget`/`semop`/`semctl`, `msgget`/`msgsnd`/`msgrcv`/`msgctl`) is absent from
`nix 0.29`–`0.31`; all calls in this crate go directly through `libc`.

TLPI reference: Chapter 48 (§48).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
TLPI book home: <https://man7.org/tlpi/>

---

## Binaries

### `svshm_create` — [`src/bin/svshm_create.rs`](src/bin/svshm_create.rs)

**TLPI §48.1** | C source: [`svshm_create.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_create.c.html)

Creates a new SysV shared memory segment or opens an existing one by key.

**Crate usage:**
- `libc::shmget(key, size, flags)` — creates or opens a segment; the `flags` field
  combines octal permission bits with `IPC_CREAT` (create if absent) and optionally
  `IPC_EXCL` (fail if already exists, analogous to `O_EXCL`).  `IPC_PRIVATE` (0)
  always creates a new segment invisible to other processes by key lookup.
- `libc::shmctl(id, IPC_RMID, null)` — used in tests to clean up segments created
  with `IPC_PRIVATE`; demonstrates deferred deletion (test verifies the segment
  exists immediately after creation).

**Key design points:**
The `shmget_create` helper returns the integer segment ID printed to stdout so that
shell scripts can capture it and pass it to other programs (`svshm_attach`, `svshm_mon`,
etc.).  Permissions default to `0o600`; the caller may supply an octal string on the
command line to override.

**Usage:**
```
svshm_create [-c] [-x] {-k <key> | -p} <size> [octal-perms]
  -c          create (IPC_CREAT)
  -x          create exclusively (IPC_CREAT | IPC_EXCL)
  -p          use IPC_PRIVATE key
  -k <key>    use numeric key
```

---

### `svshm_attach` — [`src/bin/svshm_attach.rs`](src/bin/svshm_attach.rs)

**TLPI §48.2** | C source: [`svshm_attach.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_attach.c.html)

Attaches a segment to the process address space, prints the mapped address, then
immediately detaches it.

**Crate usage:**
- `libc::shmat(shmid, std::ptr::null(), 0)` — `shmaddr = NULL` delegates address
  selection to the kernel (the only portable approach).  `flags = 0` requests
  read-write access.  The return value is `*mut c_void`; the error sentinel is
  `(void*)-1` (i.e. `addr as isize == -1`), not `NULL`, which is why the null check
  is on the `isize` cast.
- `libc::shmdt(addr)` — removes the mapping; `addr` must be exactly the value
  returned by `shmat`, not an offset into the segment.

**Key design points:**
Demonstrating that `shmat` returns an error value distinct from `NULL` (it uses
`(void *)-1`, represented as `addr as isize == -1` in Rust) is the primary teaching
point.  The program prints the kernel-chosen virtual address to illustrate that each
process may map the same segment at different addresses.

**Usage:**
```
svshm_attach <shmid>
```

---

### `svshm_mon` — [`src/bin/svshm_mon.rs`](src/bin/svshm_mon.rs)

**TLPI §48.3** | C source: [`svshm_mon.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_mon.c.html)

Displays runtime metadata for an existing segment.

**Crate usage:**
- `libc::shmctl(shmid, IPC_STAT, &raw mut ds)` — fills a `libc::shmid_ds` with
  current segment state.  The `&raw mut ds` syntax (Rust 2024 edition) obtains a
  raw pointer without creating an intermediate reference, which is the correct way
  to pass a C struct out-parameter.  Fields reported include `shm_segsz` (segment
  size in bytes), `shm_nattch` (current attach count), `shm_cpid`/`shm_lpid`
  (creator and last-attacher PIDs), and the three timestamps
  (`shm_atime`/`shm_dtime`/`shm_ctime`).

**Key design points:**
`IPC_STAT` requires at least read permission on the segment.  The attach count
`shm_nattch` is the key observable used to determine whether any process currently
holds the segment mapped — useful for deciding whether `IPC_RMID` will act
immediately or defer.

**Usage:**
```
svshm_mon <shmid>
```

---

### `svshm_info` — [`src/bin/svshm_info.rs`](src/bin/svshm_info.rs)

**TLPI §48.4** | C source: [`svshm_info.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_info.c.html)

Displays system-wide SysV shared memory usage statistics.

**Crate usage:**
- `libc::shmctl(0, 14 /*SHM_INFO*/, ptr.cast::<libc::shmid_ds>())` — the
  Linux-specific `SHM_INFO` command (integer value 14; not exported by the `libc`
  crate) writes a `shm_info` struct into the buffer and returns the highest
  currently allocated segment index.  Because `libc` does not define `SHM_INFO` or
  `struct shm_info`, this binary declares the constant locally and defines the struct
  manually from `<linux/shm.h>` field offsets for x86-64 (48 bytes, with 4 bytes of
  padding after `used_ids`).  The pointer is cast to `*mut libc::shmid_ds` to
  satisfy the C API signature; the actual data written is `shm_info`.

**Key design points:**
`SHM_INFO` is a Linux extension absent from POSIX and therefore not exported by the
`libc` crate's portable surface.  The manual `#[repr(C)] struct ShmInfo` and the cast
`(&raw mut info).cast::<libc::shmid_ds>()` demonstrate the canonical Rust pattern for
calling Linux-specific `ioctl`/`shmctl` variants that write non-standard structs.
The `_pad1: [u8; 4]` field preserves the x86-64 ABI alignment of the subsequent
`c_ulong` fields.

**Usage:**
```
svshm_info
```

---

### `svshm_lock` — [`src/bin/svshm_lock.rs`](src/bin/svshm_lock.rs)

**TLPI §48.5** | C source: [`svshm_lock.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_lock.c.html)

Locks one or more segments into physical RAM.

**Crate usage:**
- `libc::shmctl(shmid, libc::SHM_LOCK, std::ptr::null_mut())` — instructs the kernel
  to wire the segment's pages into RAM so they cannot be swapped out.  Requires the
  `CAP_IPC_LOCK` capability.  The third argument (`buf`) is ignored for `SHM_LOCK`
  and must be `NULL`.

**Key design points:**
After each successful lock the binary sleeps five seconds, matching the original C
program's behaviour so that an observer can run `svshm_mon` and confirm the segment
is still present.  Marked `[C]` (privileged operation) in the TLPI guardrail taxonomy.

**Usage:**
```
svshm_lock <shmid>...
```

---

### `svshm_unlock` — [`src/bin/svshm_unlock.rs`](src/bin/svshm_unlock.rs)

**TLPI §48.5** | C source: [`svshm_unlock.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_unlock.c.html)

Reverses a previous `SHM_LOCK`, allowing the kernel to swap the segment's pages back
to disk.

**Crate usage:**
- `libc::shmctl(shmid, libc::SHM_UNLOCK, std::ptr::null_mut())` — counterpart to
  `SHM_LOCK`; the third argument is again `NULL`.  Does not require `CAP_IPC_LOCK`
  to unlock a segment the process locked, but the caller must own or have appropriate
  permissions on the segment.

**Usage:**
```
svshm_unlock <shmid>...
```

---

### `svshm_rm` — [`src/bin/svshm_rm.rs`](src/bin/svshm_rm.rs)

**TLPI §48.6** | C source: [`svshm_rm.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_rm.c.html)

Marks one or more segments for deletion.

**Crate usage:**
- `libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut())` — marks the segment
  for deletion.  If no processes are currently attached (`shm_nattch == 0`) the
  kernel frees the memory immediately.  If one or more processes are attached the
  segment enters a "zombie" state: the key is unlinked from the IPC namespace so new
  `shmget` calls cannot find it, but the memory remains mapped in all attached
  processes until each calls `shmdt(2)`.

**Key design points:**
The destructive test (`test_remove_shm_destroys_segment`) is gated on both
`#[ignore]` and the `TLPI_ALLOW_DESTRUCTIVE` environment variable, and verifies
the deferred-deletion semantics by checking that a second `IPC_RMID` on an already-
removed segment fails with `EINVAL`.  Marked `[A]` (system-wide destructive
operation) in the TLPI guardrail taxonomy.

**Usage:**
```
svshm_rm <shmid>...
```

---

### `svshm_xfr_writer` — [`src/bin/svshm_xfr_writer.rs`](src/bin/svshm_xfr_writer.rs)

**TLPI §48.7** | C source: [`svshm_xfr_writer.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_xfr_writer.c.html)

Writer side of a producer-consumer data-transfer demo that uses SysV shared memory
as the transport and a two-semaphore SysV semaphore set for synchronisation.

**Crate usage:**
- `libc::semget(SEM_KEY, 2, IPC_CREAT | perms)` — creates a semaphore set with two
  semaphores.  Semaphore 0 (`WRITE_SEM`) controls writer access; semaphore 1
  (`READ_SEM`) controls reader access.
- `libc::semctl(semid, sem_num, SETVAL, val)` — initialises each semaphore to its
  starting value: `WRITE_SEM = 1` (writer may proceed immediately), `READ_SEM = 0`
  (reader blocks until writer signals).  `SETVAL` is 16 on Linux; defined as a local
  constant because `libc` does not export it directly in all configurations.
- `libc::semop(semid, &mut sembuf, 1)` — atomically applies a single operation.
  A `sem_op` of `-1` decrements (acquire/wait); `+1` increments (release/signal).
  The `sem_num` field requires `c_ushort` but the logical index is `c_int`; the
  `cast_sign_loss` / `cast_possible_truncation` lints are suppressed with an
  inline `#[allow]` after verifying the values are always 0 or 1.
- `libc::shmget(SHM_KEY, size_of::<ShmSeg>(), IPC_CREAT | perms)` — creates the
  shared segment sized exactly to the `ShmSeg` layout.
- `libc::shmat(shm_id, null(), 0)` — attaches read-write; the returned `*mut c_void`
  is immediately cast to `*mut ShmSeg` via `.cast()`.  All subsequent reads and
  writes go through raw pointer dereferences inside `unsafe` blocks with per-site
  safety comments.
- `libc::shmdt(shmp)` — detaches after the EOF block is sent.

**Shared struct layout:**
```rust
#[repr(C)]
struct ShmSeg {
    cnt: libc::c_int,   // bytes in buf; 0 signals EOF
    buf: [u8; 1024],    // data payload
}
```
`#[repr(C)]` is mandatory: both processes must agree on the exact field layout.

**Protocol:**
1. Writer initialises `WRITE_SEM = 1`, `READ_SEM = 0`.
2. Each iteration: writer decrements `WRITE_SEM` (acquires write token), fills
   `buf`, sets `cnt`, then increments `READ_SEM` (signals reader).
3. EOF: writer sets `cnt = 0` and increments `READ_SEM` without waiting for a
   final `WRITE_SEM` signal.

**Usage:**
```
svshm_xfr_writer < infile &
```

---

### `svshm_xfr_reader` — [`src/bin/svshm_xfr_reader.rs`](src/bin/svshm_xfr_reader.rs)

**TLPI §48.7** | C source: [`svshm_xfr_reader.c`](https://man7.org/tlpi/code/online/dist/svshm/svshm_xfr_reader.c.html)

Reader side of the producer-consumer demo; must be started after
`svshm_xfr_writer` has created the semaphore set and shared segment.

**Crate usage:**
- `libc::semget(SEM_KEY, 0, 0)` — opens the existing semaphore set by key; `nsems = 0`
  and `flags = 0` indicate open-only (no creation).
- `libc::shmget(SHM_KEY, 0, 0)` — opens the existing segment by key; `size = 0` and
  `flags = 0` indicate open-only.
- `libc::shmat(shm_id, null(), libc::SHM_RDONLY)` — attaches the segment read-only.
  `SHM_RDONLY` maps the pages with read-only page table entries; any write attempt
  triggers `SIGSEGV`.  The returned `*mut c_void` is cast to `*mut ShmSeg` and
  accessed only through shared references inside `unsafe` blocks.
- `libc::semop` — same `reserve`/`release` helpers as the writer.
- `libc::shmdt(shmp)` — detaches the read-only mapping after the EOF block.

**Protocol:**
1. Each iteration: reader decrements `READ_SEM` (waits for writer), reads `cnt` and
   `buf`, writes `cnt` bytes to stdout, then increments `WRITE_SEM` (unblocks writer).
2. EOF: on `cnt == 0` the reader breaks the loop, detaches, then releases `WRITE_SEM`
   one final time to allow the writer to proceed with cleanup.

**Key design points:**
Attaching the same segment with `SHM_RDONLY` in the reader enforces at the MMU level
that the reader cannot accidentally corrupt the buffer.  The final `release(WRITE_SEM)`
after detecting EOF is a protocol-level handshake that signals to the writer that the
reader has finished and both sides can clean up their semaphore and shared memory
resources safely.

**Usage:**
```
svshm_xfr_reader > outfile
```

---

## Why `libc` throughout

SysV IPC (`shmget`, `shmat`, `shmdt`, `shmctl`, `semget`, `semop`, `semctl`,
`msgget`, `msgsnd`, `msgrcv`, `msgctl`) is completely absent from `nix 0.29`
through `0.31` — confirmed by inspection of those crates' `Cargo.toml` and source.
No maintained third-party crate provides ergonomic wrappers for the full SysV IPC
suite on current stable Rust.  The `libc` crate exports the raw C types and function
signatures verbatim, making it the only viable escape hatch.  Every `unsafe` block
that calls a `libc` SysV function has a `// SAFETY:` comment explaining the
invariants that make the call sound.

## Crate dependencies

| Crate | Role |
|---|---|
| `libc` | All SysV IPC syscalls (`shmget`, `shmat`, `shmdt`, `shmctl`, `semget`, `semop`, `semctl`) |
| `anyhow` | Error propagation in `main()` and binary helpers |
| `tempfile` | Dev-dependency for integration tests that touch the filesystem |
