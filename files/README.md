# files — File Attributes (TLPI §15)

This crate contains Rust ports of the TLPI Chapter 15 example programs, covering the Linux
kernel's per-file metadata layer: the `stat` family of syscalls, ownership and permission
bits, the process-level `umask`, file timestamp manipulation, and the ext2/3/4 extended
inode flags exposed through `ioctl`. Together these programs demonstrate the full lifecycle
of file attribute inspection and modification as seen from both user-space and kernel
perspectives.

All binaries use `rustix::fs` as the primary syscall surface, with `anyhow` for top-level
error propagation in `main()`.

TLPI reference: [Chapter 15 (§15) — File Attributes](https://man7.org/tlpi/)
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Binaries

### `t_stat` — [`src/bin/t_stat.rs`](src/bin/t_stat.rs)

**TLPI §15.1** | C source: [`files/t_stat.c`](https://man7.org/tlpi/code/online/dist/files/files/t_stat.c.html)

Calls `stat(2)` and `lstat(2)` to print every field of the kernel `struct stat` for one or
more paths.

**Linux concept — the inode and `struct stat`:**
Every file on a Linux filesystem is represented by an *inode*, a kernel data structure that
holds all metadata about a file except its name. `stat(2)` copies a subset of that inode
into the user-space `struct stat`. The key fields are:

- `st_ino` — the inode number. Unique within a single filesystem; reused once the inode is
  freed (hard-link count drops to zero and no open file descriptions remain). Hard links to
  the same file share an inode number.
- `st_nlink` — the number of directory entries (hard links) that reference this inode. When
  it reaches zero and no process holds an open file descriptor to the file, the kernel frees
  the inode and reclaims the data blocks.
- `st_mode` — a 32-bit field combining the file type (upper 4 bits, e.g. `S_IFREG`,
  `S_IFDIR`, `S_IFLNK`) with the 12 permission/SUID bits. `rustix` decodes the type via
  `FileType::from_raw_mode`.
- `st_size` — logical file size in bytes. For regular files this is the highest byte written
  plus one; for sparse files the apparent size may greatly exceed the actual disk allocation
  (`st_blocks * 512`).
- `st_blocks` — number of 512-byte units allocated on disk, regardless of the filesystem
  block size. For sparse files, large ranges have no allocated blocks and read as zero.
- `st_blksize` — the preferred I/O block size reported by the filesystem (typically 4096).
  Reads and writes aligned to this size incur fewer page-cache transitions.
- `st_atime` / `st_mtime` / `st_ctime` — access, data-modification, and inode-change
  timestamps. `ctime` is updated by the kernel on *any* metadata change (chmod, chown,
  link, rename, write), not just explicit timestamp modifications — it is emphatically *not*
  a creation timestamp.
- `st_dev` — encodes the major and minor device numbers of the filesystem's block device.
  The split (`st_dev >> 8` for major, `st_dev & 0xff` for minor) is a Linux convention, not
  POSIX-portable.

`lstat(2)` differs from `stat(2)` in exactly one way: if the final path component is a
symbolic link, `lstat` returns the symlink's own inode metadata rather than following the
link. The `print_stat` helper selects the call via the `follow` boolean.

**Crate usage:**
- `rustix::fs::stat(path)` — wraps the `stat(2)` syscall; returns `rustix::fs::Stat`, a
  type-safe mirror of the kernel `struct stat` with named fields.
- `rustix::fs::lstat(path)` — wraps `lstat(2)`; identical return type to `stat` but does
  not traverse the final symlink component.
- `rustix::fs::FileType::from_raw_mode(st_mode)` — extracts the file-type nibble from the
  raw mode word and converts it to a safe enum, avoiding magic bitmask comparisons.

---

### `file_perms` — [`src/bin/file_perms.rs`](src/bin/file_perms.rs)

**TLPI §15.4** | C source: [`files/file_perms.c`](https://man7.org/tlpi/code/online/dist/files/files/file_perms.c.html)

Reads the current permission bits of a file, applies a user-supplied octal mode via
`chmod(2)`, and prints the before/after modes.

**Linux concept — permission bits and `chmod(2)`:**
The lower 12 bits of `st_mode` form the file's permission word:

```
Bit position:  11  10   9    8   7   6    5   4   3    2   1   0
Meaning:       SUID SGID SVTX  ur  uw  ux   gr  gw  gx   or  ow  ox
```

- **SUID (bit 11, `04000`)**: when set on an executable, the kernel sets the process's
  effective UID to the file's owner UID on `execve`. On a directory it has no standard
  effect on Linux.
- **SGID (bit 10, `02000`)**: analogous to SUID but for GID. On a directory it causes new
  files and subdirectories to inherit the directory's GID rather than the creating process's
  effective GID — critical for shared project directories.
- **Sticky bit (bit 9, `01000`)**: on a directory, restricts deletion and renaming to the
  file's owner, the directory's owner, or root — the classic behaviour of `/tmp`.

`chmod(2)` *replaces* the entire 12-bit permission word atomically; it does not merge with
the existing bits. The caller must supply all desired bits in a single call, which is why the
program reads the current mode with `stat` before printing it rather than modifying
in-place.

**Privilege constraint:** only the file owner or a process with `CAP_FOWNER` may call
`chmod`. Changing ownership with `chown` clears SUID/SGID as a kernel security measure.

The display masks `st_mode & 0o7777` to strip the file-type nibble (bits 15–12), showing
only the permission portion.

**Crate usage:**
- `rustix::fs::stat(path)` — reads `st_mode` before and after the change to verify the
  result.
- `rustix::fs::chmod(path, mode)` — wraps `chmod(2)`; the `Mode` bitfield type carries the
  permission bits. `Mode::from_bits_retain(value)` constructs a `Mode` from a raw `u32`
  octal value, preserving any bits that don't correspond to named constants.
- `rustix::fs::Mode` — a `bitflags!`-derived type whose variants (`RUSR`, `WUSR`, `XUSR`,
  etc.) correspond one-to-one with the POSIX `S_I*` constants.

---

### `t_chown` — [`src/bin/t_chown.rs`](src/bin/t_chown.rs)

**TLPI §15.3** | C source: [`files/t_chown.c`](https://man7.org/tlpi/code/online/dist/files/files/t_chown.c.html)

Changes the owning UID and/or GID of a file, with `skip` meaning "leave unchanged". Prints
the resulting `st_uid`/`st_gid` after the syscall.

**Linux concept — file ownership and `chown(2)`:**
Each inode records two numeric identifiers: the owner UID and the owner GID. They control
permission checks (which of the rwx triplets applies) and are the targets of the SUID/SGID
mechanism.

`chown(2)` semantics:
- Passing `-1` (as `uid_t` or `gid_t`) for either field leaves that field unchanged. The
  `rustix` API models this cleanly as `Option<Uid>` / `Option<Gid>`, where `None` is
  converted to the `-1` sentinel internally.
- An *unprivileged* process may only change the GID to one of its own supplementary groups;
  it cannot change the UID at all. Attempting either with insufficient privilege returns
  `EPERM`.
- A process with `CAP_CHOWN` can change either field to any value.
- The kernel *clears SUID and SGID* on `chown` of a regular file when called by a
  non-privileged process — this prevents privilege escalation by renaming a SUID binary to a
  different owner.

`lchown(2)` operates on the symlink itself rather than its target. The `rustix::fs::chown`
function uses `fchownat(2)` with `AT_SYMLINK_NOFOLLOW` when passed a path, which mirrors
`lchown` behaviour. The binary follows a path argument and therefore calls the
`AT_EMPTY_PATH`-free variant that resolves symlinks by default.

**Crate usage:**
- `rustix::fs::chown(path, Option<Uid>, Option<Gid>)` — wraps `fchownat(2)`. Passing `None`
  for a field internally supplies `-1` to the kernel, leaving that ownership field untouched.
- `rustix::fs::Uid::from_raw(u32)` / `rustix::fs::Gid::from_raw(u32)` — construct typed UID
  and GID wrappers from raw numeric values parsed from the command line.
- `rustix::fs::stat(path)` — re-reads `st_uid`/`st_gid` to confirm the ownership change.
- `rustix::process::getuid()` / `rustix::process::getgid()` — used in the integration test
  to obtain the current process's UID/GID for a round-trip ownership test that does not
  require `CAP_CHOWN`.
- `caps::has_cap(None, CapSet::Effective, Capability::CAP_CHOWN)` — probes the effective
  capability set at test time to branch between "expect success" and "expect EPERM" paths.

---

### `t_umask` — [`src/bin/t_umask.rs`](src/bin/t_umask.rs)

**TLPI §15.4.6** | C source: [`files/t_umask.c`](https://man7.org/tlpi/code/online/dist/files/files/t_umask.c.html)

Sets the process umask to a user-supplied octal value, creates a file requesting mode
`0666`, and prints the resulting actual permissions to demonstrate masking.

**Linux concept — the process file-creation mask (`umask`):**
Every process carries a *umask*, a set of permission bits that the kernel silently clears
from the `mode` argument of `open(2)`, `creat(2)`, `mkdir(2)`, `mknod(2)`, `mkfifo(2)`,
and related syscalls. The effective mode is:

```
actual_mode = requested_mode & ~umask
```

For example, requesting `0666` with umask `022` yields `0666 & ~022 = 0644`. This provides
a system-wide mechanism for restricting default file permissions without requiring
application code to be security-aware. Typical production values are `022` (disallow group
and other write) for servers, and `002` (allow group write) for interactive users in a
shared-project group.

Key properties of `umask(2)`:
- The call always succeeds — there is no failure mode.
- It sets a *new* mask and returns the *previous* mask in one atomic operation. There is no
  read-only query; to inspect the current umask without changing it, one must call
  `umask(0)` then `umask(old)`.
- The umask is per-process (stored in the kernel `task_struct`) and is inherited across
  `fork(2)` but reset by the shell or `init` on login. It is not preserved across `execve`
  unless the program or shell explicitly sets it.
- The mask only ever *removes* permission bits — it cannot grant bits not requested by the
  application. It does not affect `fchmod(2)` or explicit `chmod(2)` calls made after
  creation.

**Crate usage:**
- `rustix::process::umask(Mode)` — wraps `umask(2)`. Returns the previous mask as a `Mode`
  value. Unlike the libc call, the rustix wrapper is type-safe; raw octal constants are
  converted via `Mode::from_bits_retain`.
- `rustix::fs::open(path, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC, mode)` — creates
  the file with the nominal `0666` mode. The kernel applies the umask during this syscall
  before writing the inode's mode field; the `open` call itself has no knowledge of the
  masking.
- `rustix::fs::stat(path)` — reads back `st_mode & 0o7777` to display the actual
  permissions written to disk after masking.

---

### `chiflag` — [`src/bin/chiflag.rs`](src/bin/chiflag.rs)

**TLPI §15.5** | C source: [`files/chiflag.c`](https://man7.org/tlpi/code/online/dist/files/files/chiflag.c.html)

Sets or clears the **immutable** (`FS_IMMUTABLE_FL`) inode flag on a file using the
`FS_IOC_GETFLAGS` / `FS_IOC_SETFLAGS` ioctl commands.

**Linux concept — extended inode flags:**
Beyond the POSIX 12-bit permission word, Linux ext2/ext3/ext4 (and btrfs, xfs in part)
maintain a second set of per-inode flags in the `i_flags` field. These flags are *not*
accessible through standard POSIX interfaces; they require two filesystem-specific `ioctl`
commands:

- **`FS_IOC_GETFLAGS`** (`0x80046601`): copies the 32-bit flag word from the kernel inode
  into user space.
- **`FS_IOC_SETFLAGS`** (`0x40046602`): writes a new flag word to the inode.

Notable flags (the user-visible ones from `lsattr(1)`/`chattr(1)`):

| Flag constant | `lsattr` char | Meaning |
|---|---|---|
| `FS_IMMUTABLE_FL` | `i` | File cannot be modified, deleted, renamed, or linked, even by root |
| `FS_APPEND_FL` | `a` | File can only be opened `O_APPEND`; no overwrite |
| `FS_NODUMP_FL` | `d` | Excluded from `dump(8)` backups |
| `FS_SYNC_FL` | `S` | Writes are synchronous (like `O_SYNC` on every write) |
| `FS_COMPR_FL` | `c` | Transparent compression (filesystem-dependent) |

The **immutable flag** is particularly powerful: a file with `FS_IMMUTABLE_FL` set resists
modification by any process, including root. The flag itself can only be toggled by a
process with `CAP_LINUX_IMMUTABLE` (typically `root` on a normal system). This is distinct
from standard DAC (`chmod`/`chown`) permission checks.

The ioctl only requires an open file descriptor with `O_RDONLY` — the kernel checks
`CAP_LINUX_IMMUTABLE` separately from the file's open mode when evaluating `SETFLAGS`.

**Crate usage:**
- `rustix::fs::open(path, OFlags::RDONLY, Mode::empty())` — opens the file read-only;
  sufficient for both `GETFLAGS` and `SETFLAGS` since the capability check is independent.
- `rustix::fs::ioctl_getflags(fd.as_fd())` — type-safe wrapper around `FS_IOC_GETFLAGS`;
  returns `rustix::fs::IFlags`, a `bitflags!` type whose variants include `IMMUTABLE`,
  `APPEND`, `SYNC`, etc.
- `rustix::fs::ioctl_setflags(fd.as_fd(), IFlags)` — type-safe wrapper around
  `FS_IOC_SETFLAGS`; the kernel validates `CAP_LINUX_IMMUTABLE` and returns `EPERM` if the
  flag is absent.
- `rustix::fs::IFlags::IMMUTABLE` — the `FS_IMMUTABLE_FL` bit constant. The program reads
  the full flag word, modifies only this bit with bitwise OR or AND-NOT, and writes back the
  whole word, preserving all other flags unchanged.

---

### `t_utime` — [`src/bin/t_utime.rs`](src/bin/t_utime.rs)

**TLPI §15.2** | C source: [`files/t_utime.c`](https://man7.org/tlpi/code/online/dist/files/files/t_utime.c.html)

Sets a file's `atime` and `mtime` to caller-supplied Unix timestamps (seconds precision),
using `utimensat(2)` as the modern superseded replacement for `utime(2)`.

**Linux concept — file timestamps and `utime(2)` / `utimes(2)` / `utimensat(2)`:**
Every inode records three timestamps, all stored as `struct timespec` (seconds + nanoseconds)
in the kernel:

- **`atime`** (last access time): updated on `read(2)`, `readdir(2)`, `execve(2)`, and
  similar operations that consume file data. Kernel mount options like `noatime` and
  `relatime` suppress updates for performance.
- **`mtime`** (last data-modification time): updated when file content changes (`write(2)`,
  `truncate(2)`, `mmap` dirty pages flushed). Crucially, `mtime` is *not* updated by
  metadata-only changes.
- **`ctime`** (inode-change time): updated by the kernel on *any* inode change — content
  writes, `chmod`, `chown`, `link`, `rename`, `unlink`. Unlike the other two, `ctime` cannot
  be set to an arbitrary value by user space (only processes with `CAP_FOWNER` + Linux 6.x
  `futimens` can influence it indirectly).

The timestamp-setting API evolution:
1. **`utime(2)`** — POSIX.1-1988; accepts `struct utimbuf` with second-precision `actime`
   and `modtime` fields.
2. **`utimes(2)`** — POSIX.1-2001; accepts an array of two `struct timeval` (microsecond
   precision).
3. **`utimensat(2)`** — Linux 2.6.22; nanosecond precision, works relative to a directory
   fd, supports `UTIME_NOW` and `UTIME_OMIT` sentinel values, can target symlinks directly
   with `AT_SYMLINK_NOFOLLOW`.

This binary uses `utimensat` with `tv_nsec = 0` to demonstrate second-precision behaviour
equivalent to the original `utime(2)`, while using the modern API throughout.

**Privilege rule:** to set timestamps to *arbitrary* values, the caller must own the file or
hold `CAP_FOWNER`. An unprivileged non-owner process may only reset both timestamps to "now"
(done by passing `NULL` in C or `UTIME_NOW` in `tv_nsec`).

**Crate usage:**
- `rustix::fs::utimensat(dirfd, path, &Timestamps, AtFlags)` — wraps `utimensat(2)`.
  `CWD` as the directory fd makes the path relative to the current working directory,
  equivalent to the non-`at` variants. `AtFlags::empty()` means follow symlinks.
- `rustix::fs::Timestamps { last_access: Timespec, last_modification: Timespec }` — the
  rustix struct whose fields map directly to the two `struct timespec` elements of the
  `utimensat` call.
- `rustix::time::Timespec { tv_sec, tv_nsec }` — mirrors the POSIX `struct timespec`.
  Setting `tv_nsec = 0` gives second-precision, the same resolution as `utime(2)`.

---

### `t_utimes` — [`src/bin/t_utimes.rs`](src/bin/t_utimes.rs)

**TLPI §15.2** | C source: [`files/t_utimes.c`](https://man7.org/tlpi/code/online/dist/files/files/t_utimes.c.html)

Sets a file's `atime` and `mtime` with full nanosecond precision by accepting four arguments:
seconds and nanoseconds for each timestamp independently.

**Linux concept — nanosecond timestamp precision and `utimensat(2)`:**
`utimensat(2)` (Linux 2.6.22+, POSIX.1-2008) is the definitive timestamp-setting API. It
offers three capabilities not present in older interfaces:

1. **Nanosecond precision**: the kernel inode stores timestamps as `struct timespec` with
   nanosecond resolution (subject to the underlying filesystem — ext4, XFS, btrfs all
   support nanoseconds; FAT does not). `utimensat` exposes the full resolution.

2. **Independent field updates via sentinel `tv_nsec` values**: when `tv_nsec` is set to
   `UTIME_OMIT` (the constant `1000000002`), the corresponding timestamp field is not
   written at all. When set to `UTIME_NOW` (the constant `1000000001`), the kernel uses the
   current wall-clock time. These sentinels are reserved values outside the valid nanosecond
   range `[0, 999999999]` and are checked by the kernel before the capability test, meaning
   `UTIME_NOW` can be used even by non-owners.

3. **`AT_SYMLINK_NOFOLLOW` support**: passing this flag in the `AtFlags` argument updates
   the timestamps of the symlink inode itself rather than its target — not possible with
   `utime(2)` or `utimes(2)`.

This binary exercises the full nanosecond interface, making the sub-second precision visible.
The results can be inspected with `stat --format="%x %y" file` or `ls --full-time`.

**Crate usage:**
- `rustix::fs::utimensat(CWD, path, &Timestamps, AtFlags::empty())` — the same rustix
  wrapper used by `t_utime`, but here `tv_nsec` is supplied from command-line arguments
  rather than hardcoded to zero. The kernel enforces that `tv_nsec` is in `[0, 999999999]`
  or is one of the two sentinel values; other values return `EINVAL`.
- `rustix::fs::Timestamps` / `rustix::time::Timespec` — same structs as `t_utime`; the
  distinction is that `tv_nsec` fields are now live user inputs, demonstrating that the
  kernel stores and returns sub-second precision faithfully.

---

## Crate dependency overview

| Crate | Role in this chapter |
|---|---|
| `rustix::fs` | `stat`, `lstat`, `chmod`, `chown`, `umask`, `open`, `ioctl_getflags`, `ioctl_setflags`, `utimensat` — all primary syscall wrappers |
| `rustix::process` | `umask` (process mask), `getuid`, `getgid` (in tests) |
| `rustix::time` | `Timespec` struct used with `utimensat` |
| `anyhow` | Error propagation in all `main()` functions |
| `caps` (dev) | Probes `CAP_CHOWN` / `CAP_LINUX_IMMUTABLE` in tests to branch gracefully |
| `tempfile` (dev) | Creates isolated temporary files and directories in tests |
| `rstest` (dev) | Parameterised test cases |

The crate deliberately avoids `nix` and `libc` for the core functionality: every syscall in
TLPI §15 has a safe, type-checked equivalent in `rustix::fs` or `rustix::process`.
