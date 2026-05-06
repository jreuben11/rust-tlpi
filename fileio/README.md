# fileio — File I/O (TLPI §4–5)

These binaries cover the universal I/O model that is the foundation of the entire Linux
API: the five core syscalls (`open`, `read`, `write`, `lseek`, `close`) and the POSIX
extensions that build on them (`readv`/`writev`, `truncate`/`ftruncate`, `close_range`).
Together they demonstrate how the kernel's three-level descriptor → open-file-description
→ inode indirection works, the atomicity guarantees (and traps) that `O_APPEND` and
`O_EXCL` provide, how sparse files are created, and how large-file offsets are handled
on 64-bit Linux.

TLPI reference: Chapter 4 (§4) and Chapter 5 (§5).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `copy` — [`src/bin/copy.rs`](src/bin/copy.rs)
**TLPI §4.1** | C source: [`copy.c`](https://man7.org/tlpi/code/online/dist/fileio/copy.c.html)

The simplest illustration of the universal I/O model: open two file descriptors, loop
on `read(2)` into a fixed-size buffer, and `write(2)` every byte read out to the
destination. The program mirrors the C example in TLPI §4 exactly.

Two aspects of real-world I/O that the example deliberately exposes:

1. **Short reads**: `read(2)` is permitted to return fewer bytes than requested when
   the kernel has fewer bytes immediately available (e.g., the last block of a file is
   smaller than the buffer). The return value of 0 is the EOF sentinel; positive values
   are always valid even if smaller than `BUF_SIZE`.

2. **Short writes**: `write(2)` can also return a short count if the kernel's write
   buffer is momentarily full (common with pipes and sockets; rare but possible with
   regular files and very large writes). The program wraps each write in a loop:
   `while written < n { written += write(...) }`.

The source file is closed implicitly when the `OwnedFd` returned by `rustix::fs::open`
is dropped at the end of the enclosing scope — this is idiomatic Rust and equivalent to
the C `close(2)` call.

**Crate usage:**
- `rustix::fs::open(path, OFlags::RDONLY, Mode::empty())` — maps to `open(2)` with
  `O_RDONLY`. `Mode::empty()` passes permission bits of 0 to the kernel; since
  `O_CREAT` is absent the mode argument is ignored, but must still be supplied.
- `rustix::fs::open(path, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC, Mode::from_bits_retain(0o644))` —
  `O_WRONLY | O_CREAT | O_TRUNC` creates the file if absent and truncates it to zero
  length if present. The mode `0o644` (`rw-r--r--`) is applied to the new inode after
  masking with the process umask.
- `rustix::io::read(fd, &mut buf)` — safe wrapper around `read(2)`. Returns a `usize`
  (bytes actually read), which rustix converts from the kernel's `ssize_t` return,
  mapping negative values to typed `Errno` errors.
- `rustix::io::write(fd, &buf[written..n])` — safe wrapper around `write(2)`. The slice
  `&buf[written..n]` passes a pointer and a length to the kernel; rustix fills in the
  `iovec`-equivalent internally.

---

### `seek_io` — [`src/bin/seek_io.rs`](src/bin/seek_io.rs)
**TLPI §4.7** | C source: [`seek_io.c`](https://man7.org/tlpi/code/online/dist/fileio/seek_io.c.html)

An interactive command-driven tool for exploring arbitrary seek-and-I/O patterns on a
single open file descriptor. It accepts a sequence of operation tokens on the command
line (`r<n>`, `R<n>`, `w<str>`, `s<off>`) and executes each in order, printing the
result. This lets you interactively construct sparse files, observe holes, and verify
that `SEEK_SET` and `SEEK_END` position the offset correctly.

The key kernel concept is that `lseek(2)` **only moves the per-descriptor offset stored
in the open file description** — it does not touch the inode, issue any I/O, or cause
any data to be written. Seeking past the current end-of-file is legal; the gap becomes a
hole. The hole materialises as NUL bytes when read back, but on sparse-file-capable
filesystems (ext4, XFS, btrfs, tmpfs) the gap consumes no disk blocks. The file's
`st_size` reflects the logical size including the hole, while `st_blocks` counts only
the actually-allocated 512-byte blocks.

`SEEK_END` with a negative offset is the correct way to seek relative to EOF. Seeking
with a positive `SEEK_END` offset extends the file and is not an error on Linux.

**Crate usage:**
- `rustix::fs::open(path, OFlags::RDWR | OFlags::CREATE, Mode::from_bits_retain(0o644))` —
  `O_RDWR` opens for both reading and writing in one `open(2)` call. `O_CREAT` without
  `O_TRUNC` creates the file if absent but leaves existing content intact.
- `rustix::fs::seek(fd, SeekFrom::Start(offset))` — maps to `lseek(fd, offset, SEEK_SET)`.
  `rustix::fs::SeekFrom` is a re-export of `std::io::SeekFrom`; `Start` → `SEEK_SET`,
  `Current(n)` → `SEEK_CUR`, `End(n)` → `SEEK_END`. Returns the new absolute offset.
- `rustix::io::read` / `rustix::io::write` — same as `copy`, but operating at an
  arbitrary file position.

---

### `atomic_append` — [`src/bin/atomic_append.rs`](src/bin/atomic_append.rs)
**TLPI §5.1** | C source: [`atomic_append.c`](https://man7.org/tlpi/code/online/dist/fileio/atomic_append.c.html)

A race-condition demonstration. The program writes N single-byte records to a file,
either with `O_APPEND` (atomic, correct) or without it (racy). Running two instances
simultaneously in "racy" mode on the same file typically produces a final file smaller
than `2 * N` bytes, because both processes read the same EOF offset, both write at that
offset, and one write clobbers the other.

`O_APPEND` eliminates the race by making the seek-to-end and write a single atomic
kernel operation. From `open(2)` man page: "The file offset is set to the end of the
file prior to each write. The adjustment of the file offset and the write operation are
performed as an atomic step." The kernel holds `i_rwsem` (the inode's read-write
semaphore) across the extend-and-write path, ensuring no other writer can insert between
them.

Note that `O_APPEND` does **not** make `writev(2)` atomic with respect to other writers
when writing multiple non-contiguous records; it only ensures that each individual
`write(2)` (or `writev(2)`) is placed contiguously at the end.

**Crate usage:**
- `rustix::fs::open(path, OFlags::WRONLY | OFlags::APPEND | OFlags::CREATE, ...)` —
  `O_APPEND` is the critical flag. Subsequent `write(2)` calls atomically advance the
  file offset to the current end before writing, regardless of what `lseek` may have
  done previously.
- `rustix::fs::seek(fd, SeekFrom::End(0))` — in the racy (non-`O_APPEND`) mode,
  this separately seeks to EOF. The gap between this `lseek` and the subsequent
  `write(2)` is the race window.
- `rustix::io::write(fd, b"x")` — a single-byte write; chosen to maximise the
  probability of interleaving in the racy mode.

---

### `bad_exclusive_open` — [`src/bin/bad_exclusive_open.rs`](src/bin/bad_exclusive_open.rs)
**TLPI §5.3** | C source: [`bad_exclusive_open.c`](https://man7.org/tlpi/code/online/dist/fileio/bad_exclusive_open.c.html)

Demonstrates the TOCTOU (Time-Of-Check / Time-Of-Use) vulnerability in the two-step
"check then create" pattern, and then the correct atomic fix with `O_CREAT | O_EXCL`.

**The broken pattern (`bad` mode):** calls `stat(2)` to test whether the file exists,
then calls `open(2)` if it does not. Between the `stat` and the `open`, the scheduler
can preempt the process and let a second process also pass the `stat` check. Both then
proceed to `open` and both succeed — neither gets an error, so neither knows it lost the
race. The resulting file contains output from the later writer only.

**The atomic fix (`good` mode):** `O_CREAT | O_EXCL` is a single atomic test-and-create.
The kernel holds the directory's inode lock (`d_rwsem`) for the entire duration: it
checks whether the dentry exists and creates the file in one indivisible step. If the
file already exists, `open(2)` fails immediately with `EEXIST` — the caller knows
unambiguously that it lost the race. This is the standard way to implement file-based
locking on Linux (though `flock(2)` and POSIX record locks are preferable for that
purpose).

**Crate usage:**
- `rustix::fs::stat(path)` — maps to `stat(2)`. Returns `Ok(libc::stat)` if the file
  exists, `Err(Errno::NOENT)` if it does not. Here we only care whether it returns `Ok`
  or `Err`, using `.is_ok()` as a boolean existence check.
- `rustix::fs::open(path, OFlags::WRONLY | OFlags::CREATE, ...)` — the racy path: opens
  without `O_EXCL`, creating the file if absent. A concurrent creator wins silently.
- `rustix::fs::open(path, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL, ...)` — the
  atomic path: `O_EXCL` causes `open(2)` to fail with `EEXIST` if another process
  created the file between the two calls. rustix maps `EEXIST` to `Errno::EXIST`.

---

### `close_range` — [`src/bin/close_range.rs`](src/bin/close_range.rs)
**TLPI §5.11** | C source: [`t_close_range.c`](https://man7.org/tlpi/code/online/dist/fileio/t_close_range.c.html)

Exercises the `close_range(2)` syscall added in Linux 5.9 (glibc 2.34). It closes all
open file descriptors in the range `[first, last]` in a single syscall, replacing the
slow loop `for fd in 3..OPEN_MAX { close(fd); }` that was the pre-5.9 idiom for "close
all fds before exec".

`close_range` has three behavioural modes controlled by `flags`:
- `flags=0`: close every open fd in the range immediately (what this binary does).
- `CLOSE_RANGE_UNSHARE` (Linux 5.9): if the process shares its fd table with other
  threads, unshare it first, then close.
- `CLOSE_RANGE_CLOEXEC` (Linux 5.11): instead of closing, set the `FD_CLOEXEC` flag on
  each fd. Useful just before `execve` when you want the kernel to close the fds
  automatically on exec rather than having them open in the child.

Unlike `close(2)`, `close_range` silently skips fds that are already closed — no
`EBADF` is returned for gaps in the descriptor table.

`rustix` 1.x does not yet expose `close_range`, so the implementation falls back to a
direct `libc::syscall(SYS_close_range, ...)`. This is the documented escape-hatch
pattern from CLAUDE.md.

**Crate usage:**
- `libc::syscall(libc::SYS_close_range, first: u32, last: u32, flags: u32)` — raw
  syscall wrapper. `SYS_close_range` is syscall number 436 on x86_64. The kernel
  signature is `int close_range(unsigned int first, unsigned int last, unsigned int flags)`.
  `libc::syscall` returns `c_long`; we check for `== 0` (success) and read
  `std::io::Error::last_os_error()` on failure, which reads `errno` from the thread-local
  glibc `errno` location.

---

### `large_file` — [`src/bin/large_file.rs`](src/bin/large_file.rs)
**TLPI §5.10** | C source: [`large_file.c`](https://man7.org/tlpi/code/online/dist/fileio/large_file.c.html)

Demonstrates sparse-file creation and large-file offsets. Seeks to an arbitrary
64-bit offset and writes a single byte; the gap between byte 0 and the written byte
is a hole — no disk blocks are allocated for it, but `stat(2)` reports the full
logical size.

On 32-bit Linux the `off_t` type is 32 bits wide, limiting file offsets to ±2 GiB.
The historical workarounds — `_FILE_OFFSET_BITS=64`, `O_LARGEFILE`, `open64`, `lseek64`
— are completely irrelevant on 64-bit Linux (x86_64, aarch64), where `off_t` is always
64-bit and Rust's `i64` / `u64` offset types map cleanly. rustix uses native 64-bit
types throughout, so there is no special handling needed.

**Sparse file mechanics:** after `lseek(fd, offset, SEEK_SET)` the kernel only updates
the in-memory inode's `i_size` field if offset > current `i_size`; no disk I/O happens.
The actual block allocation is deferred until `write(2)` is called. The resulting file
has `st_size = offset + 1` but `st_blocks` counts only the one 512-byte block that was
actually written (or a few, depending on filesystem block size alignment). The hole reads
as zero bytes on any subsequent `read(2)` without touching disk.

**Crate usage:**
- `rustix::fs::open(path, OFlags::RDWR | OFlags::CREATE, Mode::from_bits_retain(0o644))` —
  same as `seek_io`: read-write open, creating the file if absent.
- `rustix::fs::seek(fd, SeekFrom::Start(offset.cast_unsigned()))` — `i64` → `u64` cast
  via the `cast_unsigned()` method (validated non-negative first). Maps to
  `lseek(fd, offset, SEEK_SET)`.
- `rustix::io::write(fd, b"x")` — writes the single byte that officially extends the
  file and materialises the trailing hole.
- `rustix::fs::stat(path)` — returns the `libc::stat` struct; `st.st_size` shows the
  logical size and `st.st_blocks` shows the allocated 512-byte block count.

---

### `multi_descriptors` — [`src/bin/multi_descriptors.rs`](src/bin/multi_descriptors.rs)
**TLPI §5.4** | C source: [`multi_descriptors.c`](https://man7.org/tlpi/code/online/dist/fileio/multi_descriptors.c.html)

Illustrates the three-level kernel indirection and what "sharing a file description"
means in practice:

```
Process fd table        Kernel open file descriptions        Inodes
──────────────         ────────────────────────────────     ──────
fd1  ─────────────────► description A (offset, flags) ─────► inode
fd2  ─────────────────► description B (offset, flags) ─╮
fd3  ─────────────────► description A (offset, flags) ─┘    (same inode)
                        (fd1 and fd3 share description A)
```

`fd1` and `fd2` are created by two independent `open(2)` calls on the same path. Each
call allocates a new open file description in the kernel with its own independent offset,
flags, and access mode. They point to the same inode but are otherwise completely
isolated.

`fd3` is created by `dup(fd1)`. `dup(2)` allocates a new entry in the process's fd
table but makes it point to the **same open file description** as `fd1`. Reads or
writes through either `fd1` or `fd3` advance the same underlying offset — you can
observe this by reading through `fd1` and then reading through `fd3`: the `fd3` read
starts where `fd1` left off.

This sharing model is inherited across `fork(2)` (child inherits all parent's fds,
sharing descriptions) and is the mechanism behind shell I/O redirection.

**Crate usage:**
- `rustix::io::dup(fd.as_fd())` — wraps `dup(2)`. Returns a new `OwnedFd` pointing to
  the same open file description. rustix uses `dup(2)` rather than `dup3(2)` here (no
  `O_CLOEXEC` requested), but the kernel's behaviour is equivalent to `fcntl(F_DUPFD)`.
- `rustix::fs::seek(fd, SeekFrom::Current(0))` — passing offset 0 to `SEEK_CUR` reads
  the current position without moving it. This is the standard "tell" idiom, equivalent
  to C's `ftell(3)`. It works because `lseek(2)` always returns the new absolute offset,
  and adding 0 to the current position is a no-op.

---

### `t_readv` — [`src/bin/t_readv.rs`](src/bin/t_readv.rs)
**TLPI §5.7** | C source: [`t_readv.c`](https://man7.org/tlpi/code/online/dist/fileio/t_readv.c.html)

Demonstrates scatter/gather I/O via `writev(2)` and `readv(2)`. The kernel processes
the vector of `iovec` structs in one syscall, gathering data from (or scattering data
into) multiple non-contiguous userspace buffers without any intermediate allocation.

`writev(2)` guarantees that on a regular file the entire write is atomic with respect
to other `writev`/`write` callers: no other process's data can be interleaved in the
middle of one `writev`. This is stronger than calling `write` twice in sequence, where
another process could write between the two calls.

`readv(2)` fills the destination buffers in order: `buf1` is filled first, then `buf2`,
then `buf3`. If the total available data is less than the sum of all buffer sizes, the
last buffer(s) may be partially or entirely unfilled. The return value is the total
number of bytes placed across all buffers.

The practical motivation: network packet headers and payloads, or struct fields that
live in separate allocations, can be written in one syscall without a temporary
concatenation buffer. This reduces both allocations and the number of syscalls.

**Crate usage:**
- `rustix::io::IoSlice::new(bytes)` — a safe wrapper around `const struct iovec`
  (read-only). `IoSlice` is a thin newtype over `std::io::IoSlice`, which itself is a
  `#[repr(transparent)]` wrapper of `libc::iovec`. rustix's version ensures the lifetime
  is tied to the slice, preventing dangling pointers.
- `rustix::io::IoSliceMut::new(&mut buf)` — mutable variant, wrapping `struct iovec`
  for scatter reads. Analogous to `std::io::IoSliceMut`.
- `rustix::io::writev(fd, &iov)` — wraps `writev(2)`. Takes a slice of `IoSlice` values.
  Returns the total bytes written as `usize`.
- `rustix::io::readv(fd, &mut iov)` — wraps `readv(2)`. Takes a mutable slice of
  `IoSliceMut` values; the buffers are filled in index order.

---

### `t_truncate` — [`src/bin/t_truncate.rs`](src/bin/t_truncate.rs)
**TLPI §5.8** | C source: [`t_truncate.c`](https://man7.org/tlpi/code/online/dist/fileio/t_truncate.c.html)

Exercises both flavours of file resizing: `truncate(2)` (path-based) and
`ftruncate(2)` (fd-based). Both set the file's size to an exact length:

- If `length` < current size: the excess bytes beyond `length` are discarded and the
  blocks freed. The inode's `i_size` is updated immediately; any mmapped regions beyond
  the new size will trigger `SIGBUS` on access.
- If `length` > current size: the file is extended. The gap reads as NUL bytes and, on
  sparse-file-capable filesystems, consumes no disk blocks (same hole mechanism as
  `seek_io` and `large_file`). This is a common way to pre-allocate database files.

`truncate(2)` operates by pathname and therefore requires write permission on the file.
It also has a TOCTOU window: the file could be replaced between the permission check and
the actual truncation. `ftruncate(2)` operates on an open `fd` that must have been
opened with write access (`O_WRONLY` or `O_RDWR`). Because the fd is a stable reference
to the inode (not the dentry), it is immune to the file being renamed or unlinked
underneath it.

`rustix` covers `ftruncate(2)` but deliberately omits `truncate(2)` (it is rarely the
safer choice). The `nix` crate fills the gap: `nix::unistd::truncate(path, length)`.

**Crate usage:**
- `nix::unistd::truncate(path: &str, len: i64)` — wraps `truncate(2)`. `nix` takes an
  `i64` for the length (matching the `off_t` in the POSIX signature); the binary casts
  `u64 → i64` via `cast_signed()` after validating that the value fits.
- `rustix::fs::open(path, OFlags::WRONLY, Mode::empty())` — opens the existing file for
  writing without creating or truncating it. `Mode::empty()` is valid here because no
  new file is being created.
- `rustix::fs::ftruncate(fd.as_fd(), length: u64)` — wraps `ftruncate(2)`. rustix's
  signature takes `u64` (always non-negative) rather than `off_t`; it maps to the 64-bit
  `ftruncate64` syscall on 32-bit platforms and the native `ftruncate` on 64-bit.

---

## Crate dependency rationale

| Crate | Version | Why used here |
|---|---|---|
| `rustix` | 1.x (all-apis) | Primary syscall interface for `open`, `read`, `write`, `lseek`, `stat`, `ftruncate`, `dup`, `readv`, `writev` |
| `nix` | 0.29 | `truncate(2)` by path — absent from rustix by design |
| `libc` | 0.2 | `syscall(SYS_close_range, ...)` — rustix 1.x does not expose `close_range(2)` yet |
| `anyhow` | 1.x | Error propagation and context annotation in `main()` and `run()` |

## Further reading

- TLPI book: https://man7.org/tlpi/
- `open(2)` manual: https://man7.org/linux/man-pages/man2/open.2.html
- `lseek(2)` manual: https://man7.org/linux/man-pages/man2/lseek.2.html
- `readv(2)` / `writev(2)` manual: https://man7.org/linux/man-pages/man2/readv.2.html
- `truncate(2)` / `ftruncate(2)` manual: https://man7.org/linux/man-pages/man2/truncate.2.html
- `close_range(2)` manual: https://man7.org/linux/man-pages/man2/close_range.2.html
- Sparse files on Linux: https://www.kernel.org/doc/html/latest/filesystems/ext4/about.html
