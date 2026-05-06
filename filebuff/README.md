# filebuff — File I/O Buffering (TLPI §13)

This crate covers the two-layer I/O buffering model that every Linux programmer must understand: the **kernel page cache** and the **userspace stdio buffer**.

When an application writes data, it may pass through two distinct layers before reaching stable storage. The first is the userspace buffer maintained by a buffering library (stdio in C, `BufWriter`/`LineWriter` in Rust). This layer accumulates small writes in memory and defers the `write(2)` syscall until the buffer fills or an explicit flush is triggered. The second layer is the kernel **page cache**: even after `write(2)` returns, the data typically lives in RAM-backed page frames and is flushed to the block device by the kernel's writeback daemon (`pdflush`/`kflush`) on its own schedule (controlled by `/proc/sys/vm/dirty_*` tunables). The application can force page-cache-to-disk flushing with `fsync(2)` (data + metadata), `fdatasync(2)` (data only, no metadata), or by opening with `O_SYNC`/`O_DSYNC`. To bypass the page cache altogether — useful for applications (databases, backup agents) that implement their own caching — the `O_DIRECT` flag transfers data directly between userspace buffers and the storage controller, at the cost of strict alignment requirements.

Additional kernel-level performance knobs covered by TLPI §13 include `posix_fadvise(2)` (hints to the readahead algorithm: `POSIX_FADV_SEQUENTIAL`, `POSIX_FADV_RANDOM`, `POSIX_FADV_WILLNEED`, `POSIX_FADV_DONTNEED`) and `madvise(2)` for memory-mapped files (analogous hints for the virtual memory subsystem).

TLPI reference: [Chapter 13 — File I/O Buffering](https://man7.org/tlpi/).  
C source listings: [all files by chapter](https://man7.org/tlpi/code/online/all_files_by_chapter.html).

---

## Binaries

### `copy_buf` — [`src/bin/copy_buf.rs`](src/bin/copy_buf.rs)

**TLPI §13** | C source: [`copy.c`](https://man7.org/tlpi/code/online/dist/filebuff/copy.c.html) (extended with buffering modes)

Demonstrates the performance difference between **userspace-buffered** and **unbuffered** file copy by implementing both strategies and letting the user choose at runtime.

**`buf` mode** wraps `std::fs::File` in `std::io::BufReader` and `std::io::BufWriter`. `BufReader` maintains an internal 8 KiB ring buffer: on the first `fill_buf()` call it issues a single `read(2)` syscall for up to 8192 bytes and stores the result internally. The caller drains the slice and calls `consume(n)` to advance the logical cursor without another syscall. `BufWriter` mirrors this on the write side: `write_all` feeds bytes into its own 8 KiB buffer and defers the `write(2)` syscall until the buffer is full or `flush()` is called (or the writer is dropped). The net effect is that copying a 1 MiB file incurs roughly `1 MiB / 8 KiB ≈ 128` syscalls instead of one per byte.

**`raw` mode** calls `rustix::io::read` and `rustix::io::write` directly with a 4096-byte stack buffer. Every iteration of the copy loop incurs two syscalls. The inner `write` loop handles **short writes**: the kernel's `write(2)` is not required to write all requested bytes in one call (it can be interrupted, or the kernel pipe/socket buffer can be momentarily full), so the code loops until all bytes from the read are written.

**Key detail — `O_TRUNC`**: when opening the destination in raw mode, `OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC` atomically creates the file if absent and truncates it to zero length if it already exists, equivalent to what `File::create` does internally.

**Crate usage:**
- `rustix::fs::open` / `rustix::fs::OFlags` — safe wrappers around `open(2)`. `OFlags::DIRECT` maps to `O_DIRECT`, `OFlags::TRUNC` to `O_TRUNC`, etc. The returned `OwnedFd` closes the file descriptor on drop via `close(2)`.
- `rustix::io::read` / `rustix::io::write` — safe wrappers around `read(2)` and `write(2)`. Both return a `usize` (bytes transferred), not a signed value; the `0` EOF sentinel is preserved.
- `std::io::BufReader` / `std::io::BufWriter` — Rust standard library wrappers that accumulate bytes in a heap-allocated buffer, batching kernel syscalls. Neither calls `fsync`; data may remain in the kernel page cache after the writers are dropped.

---

### `direct_read` — [`src/bin/direct_read.rs`](src/bin/direct_read.rs)

**TLPI §13.6** | C source: [`direct_read.c`](https://man7.org/tlpi/code/online/dist/filebuff/direct_read.c.html)

Shows the `O_DIRECT` kernel flag, which bypasses the page cache and issues DMA transfers straight between the userspace buffer and the storage hardware.

The Linux kernel enforces three alignment constraints for `O_DIRECT` I/O:
1. **Buffer address** must be aligned to the device's logical block size (typically 512 bytes, but 4096 bytes on 4Kn Advanced Format drives).
2. **Transfer length** must be a multiple of the logical block size.
3. **File offset** must be aligned to the logical block size.

Violations return `EINVAL`. The program uses `std::alloc::alloc` with a `Layout` specifying `align = 4096` to guarantee buffer-address alignment. The byte count is rounded up to the next multiple of 4096 with `usize::next_multiple_of`. The file offset starts at 0, which satisfies constraint 3.

Because `O_DIRECT` bypasses the page cache, a read returns data as it existed on disk at the moment of the DMA transfer — it does not benefit from any previously cached prefetches. Writes go directly to the device; dirty page-cache entries for the same blocks are **not** coherently updated (mixing `O_DIRECT` and normal I/O on the same file concurrently is undefined behaviour).

**Crate usage:**
- `rustix::fs::open` with `OFlags::RDONLY | OFlags::DIRECT` — passes `O_DIRECT` to `open(2)`. The flag is a Linux extension; POSIX does not define it.
- `rustix::io::read` — wraps `read(2)`. With `O_DIRECT` the kernel performs the I/O via the block layer without touching the page cache. The return value is the number of bytes actually transferred, which may be less than the requested aligned size if the file is shorter than the buffer.
- `std::alloc::alloc` / `std::alloc::dealloc` with `Layout::from_size_align(size, 4096)` — the only portable way in safe Rust to obtain a 4096-byte-aligned heap allocation. `Vec` and `Box` only guarantee `align_of::<T>()` alignment, which is 1 byte for `u8`.

---

### `write_bytes` — [`src/bin/write_bytes.rs`](src/bin/write_bytes.rs)

**TLPI §13.7** | C source: [`write_bytes.c`](https://man7.org/tlpi/code/online/dist/filebuff/write_bytes.c.html)

Measures the throughput cost of syscall granularity by writing a fixed number of bytes to a file in chunks of configurable size. The experiment isolates the per-`write(2)` overhead from the data-movement cost.

Each `write(2)` syscall forces a **user-to-kernel mode transition** (saving and restoring register state, switching address spaces for the syscall argument copy, updating the VFS inode's `i_mtime` and `i_size`, waking up any threads blocked on the file). At small buffer sizes (e.g., 1 byte), the syscall overhead dominates and throughput collapses. At larger sizes (e.g., 4096+ bytes), the page-cache write-combining effect takes over and throughput approaches the memory bandwidth limit.

The program also demonstrates **short-write** handling: `write(2)` is permitted to write fewer bytes than requested. The inner loop loops on `write` until all bytes in the current chunk are flushed to the kernel buffer.

**Key detail — no `fsync`**: after all `write(2)` calls return, data is in the kernel page cache, not necessarily on disk. The elapsed time measured here reflects kernel buffering performance, not disk I/O latency.

**Crate usage:**
- `rustix::fs::open` with `OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC` — creates or truncates the target file, mirroring `File::create`.
- `rustix::io::write` — each call is one `write(2)` syscall. The benchmark loop counts how many calls are needed for a given chunk size.
- `std::time::Instant` — nanosecond-resolution monotonic clock; internally uses `clock_gettime(CLOCK_MONOTONIC)`.

---

### `mix23io` — [`src/bin/mix23io.rs`](src/bin/mix23io.rs)

**TLPI §13** | C source: [`mix23io.c`](https://man7.org/tlpi/code/online/dist/filebuff/mix23io.c.html)

Illustrates the **fd-offset desynchronisation hazard** that arises when `BufReader` (buffered I/O) and `rustix::io::read` (unbuffered I/O) are used on the same underlying file descriptor.

Linux tracks a single **file offset** per open file description (not per file descriptor: duplicated fds share it). `BufReader` reads ahead in large chunks to amortise syscall cost. After its first `fill_buf()` call with a 20-byte capacity, the kernel's file offset has advanced by up to 20 bytes even though the caller only consumed 6 bytes. The `BufReader`'s internal cursor is at byte 6; the kernel's fd offset is at byte 20. A subsequent raw `rustix::io::read` call operates on the fd offset — it starts at byte 20, skipping bytes 6–19 that are already in `BufReader`'s internal buffer. Those 14 bytes are stranded: only `BufReader`'s own `read` method can see them.

This is the Rust analogue of the C rule: **never mix `fread`/`fwrite` with `read`/`write` on the same file description**. The program makes the divergence visible by printing the kernel fd offset via `lseek(SEEK_CUR, 0)` (which returns the current offset without moving it) alongside the data each reader sees.

**Crate usage:**
- `rustix::fs::seek` with `rustix::fs::SeekFrom::Current(0)` — wraps `lseek(fd, 0, SEEK_CUR)`. Returns the current file offset without changing it. Used here as an observability probe, not for repositioning.
- `rustix::io::read` — raw `read(2)` that operates on the kernel file offset, ignoring any userspace buffering layer.
- `std::io::BufReader::with_capacity(20, file)` — constructs a `BufReader` with an explicitly small buffer to make the readahead effect visible at small file sizes.
- `std::io::BufReader::get_ref()` — returns an immutable reference to the wrapped `File` so the underlying fd can be passed to `rustix` functions without moving the `BufReader`.

---

### `mix23_linebuff` — [`src/bin/mix23_linebuff.rs`](src/bin/mix23_linebuff.rs)

**TLPI §13** | C source: [`mix23_linebuff.c`](https://man7.org/tlpi/code/online/dist/filebuff/mix23_linebuff.c.html) (conceptually)

Demonstrates the three userspace buffering modes available in Rust's `std::io`: **fully buffered** (`BufWriter`) and **line-buffered** (`LineWriter`). (The third C mode, **unbuffered**, is represented by writing directly to a raw `File`.)

**`BufWriter` (fully buffered):** Writes accumulate in an 8 KiB internal buffer. The underlying `write(2)` syscall is deferred until the buffer reaches capacity or `flush()` is called explicitly. The `Drop` implementation also calls `flush()`, but any error during drop is silently discarded — this is why the code calls `flush()` explicitly before the writer goes out of scope.

**`LineWriter` (line-buffered):** Rust's `std::io::LineWriter` mirrors the behaviour of a C `stdout` connected to a terminal (`setvbuf(stdout, NULL, _IOLBF, 0)`). Every `write_all` that contains a `\n` character triggers an implicit `flush()`, emitting a single `write(2)` syscall for all pending bytes plus the newline. Data written without a trailing newline stays in the buffer until the next newline or an explicit `flush()`. This mode is critical for interactive programs: it ensures that prompts (which typically end with a newline or are flushed manually) appear before the program blocks on `read`.

**Key detail — no `fsync`**: both `BufWriter::flush()` and `LineWriter`'s implicit flush call `write(2)`, which moves data into the kernel page cache. Neither calls `fsync(2)` or `fdatasync(2)`. Data may still be lost on an unclean shutdown unless the application calls `File::sync_all()` (maps to `fsync(2)`) or `File::sync_data()` (maps to `fdatasync(2)`).

**Crate usage:**
- `std::io::BufWriter` — fully buffered wrapper; one `write(2)` syscall per `flush()` or buffer-full event.
- `std::io::LineWriter` — line-buffered wrapper; `write(2)` is called implicitly on every `\n` character encountered in any `write_all` call.
- `std::fs::File::create` — wraps `open(2)` with `O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC` and mode `0o666` (subject to `umask`). Used here only to create the test file; all subsequent I/O goes through the buffering wrappers.
