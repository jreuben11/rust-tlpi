# filesys — Filesystems (TLPI §14)

This crate covers Linux filesystem concepts from TLPI Chapter 14: querying filesystem
statistics via `statfs(2)` and `statvfs(3)`, mounting and unmounting filesystems with the
legacy `mount(2)`/`umount2(2)` interface, and the modern mount API introduced in Linux 5.2
(`open_tree(2)`, `move_mount(2)`, `fsopen(2)`, `fsconfig(2)`, `fsmount(2)`).

The VFS (Virtual Filesystem Switch) layer is Linux's filesystem abstraction: every
filesystem — whether a physical device (ext4, xfs), a virtual one (procfs, tmpfs), or a
network one (NFS, CIFS) — is presented through a common set of kernel data structures.
`statfs`/`statvfs` query those VFS structures; `mount` and the new mount API manipulate the
kernel's mount namespace, which maps VFS mount points onto directory tree positions.

TLPI reference: [Chapter 14 (§14)](https://man7.org/tlpi/)
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `t_statfs` — [`src/bin/t_statfs.rs`](src/bin/t_statfs.rs)
**TLPI §14.10** | C source: [`t_statfs.c`](https://man7.org/tlpi/code/online/dist/filesys/t_statfs.c.html)

Demonstrates the Linux-specific `statfs(2)` syscall. Given a path, the kernel traverses
the VFS mount table to locate the filesystem that contains that path, then populates a
`statfs` struct with data drawn from the filesystem's `statfs` superblock operation.

Key fields in the `struct statfs` returned by the kernel:

- `f_type` — a magic number identifying the filesystem type (e.g. `0xef53` for ext4,
  `0x9fa0` for procfs, `0x01021994` for tmpfs). These constants are defined in
  `<linux/magic.h>`. There is no portable mapping; they are Linux-specific identifiers.
- `f_bsize` — the preferred I/O block size reported by the filesystem, used for
  user-space buffering hints. This is *not* necessarily the physical block size of the
  underlying storage device.
- `f_blocks`, `f_bfree`, `f_bavail` — total, free, and available (to non-root) blocks
  in units of `f_bsize`. The distinction between `f_bfree` and `f_bavail` exists because
  Linux filesystems typically reserve a fraction of blocks for `root` use to prevent a
  completely full filesystem from becoming unbootable.
- `f_files`, `f_ffree` — total and free inode slots. On most filesystems an inode
  represents one directory entry (file, directory, symlink, etc.).

`statfs(2)` is not POSIX-standardised; programs needing portability should use `statvfs(3)`
instead. `rustix::fs::statfs` wraps the raw Linux syscall with a safe Rust API.

**Crate usage:**
- `rustix::fs::statfs(path)` — issues the `statfs(2)` syscall directly through rustix's
  safe thin wrapper. The returned `StatFs` struct exposes `f_type`, `f_bsize`, `f_blocks`,
  `f_bfree`, `f_bavail`, `f_files`, and `f_ffree` as native Rust integer fields.

---

### `t_statvfs` — [`src/bin/t_statvfs.rs`](src/bin/t_statvfs.rs)
**TLPI §14.10** | C source: [`t_statvfs.c`](https://man7.org/tlpi/code/online/dist/filesys/t_statvfs.c.html)

Demonstrates `statvfs(3)`, the POSIX-standardised counterpart to `statfs(2)`. On Linux,
`statvfs(3)` is a libc wrapper that calls `statfs(2)` internally and then translates the
result into the POSIX `statvfs` structure — making the same information available through a
portable interface.

Key differences from `statfs(2)`:

- `f_frsize` — the *fundamental* filesystem block size (the smallest allocatable unit),
  as opposed to `f_bsize` which is only a preferred I/O size. Block counts
  (`f_blocks`, `f_bfree`, `f_bavail`) are in units of `f_frsize`.
- `f_flag` — mount flags encoded as `ST_RDONLY`, `ST_NOSUID`, `ST_NODEV`, `ST_NOEXEC`,
  `ST_SYNCHRONOUS`, etc. These reflect the mount options in effect for the filesystem,
  which the VFS enforces at the call site of the relevant VFS operations.
- `f_fsid` — a filesystem identifier, not reliably useful across reboots.

The binary decodes `f_flag` into human-readable mount option strings: `ST_RDONLY`,
`ST_NOSUID`, `ST_NODEV`, and `ST_NOEXEC`. These map directly to the `MS_*` flags passed
to `mount(2)` when the filesystem was mounted.

Because rustix does not wrap `statvfs(3)` (it is a libc function, not a raw syscall),
this binary drops to `libc` directly.

**Crate usage:**
- `libc::statvfs64(path, &mut st)` — calls the 64-bit variant of `statvfs(3)` to avoid
  32-bit overflow on large filesystems. The `libc::statvfs64` struct provides the POSIX
  `f_frsize`, `f_flag`, `f_namemax` fields not present in the Linux-specific `statfs`
  struct. `libc` is used here because rustix does not expose `statvfs`.
- `libc::ST_RDONLY`, `libc::ST_NOSUID`, `libc::ST_NODEV`, `libc::ST_NOEXEC` — POSIX
  mount-flag bitmask constants for decoding `f_flag`.
- `std::mem::zeroed()` / `&raw mut` — idiomatic Rust way to initialise and pass a
  mutable pointer to a C struct for an output parameter.

---

### `t_mount` — [`src/bin/t_mount.rs`](src/bin/t_mount.rs)
**TLPI §14.8** | C source: [`t_mount.c`](https://man7.org/tlpi/code/online/dist/filesys/t_mount.c.html) | **[A] requires `CAP_SYS_ADMIN`**

Demonstrates the legacy `mount(2)` syscall. The kernel's VFS `mount` path validates the
filesystem type against the list of registered filesystem drivers, allocates a new
`vfsmount` struct, and links it into the caller's mount namespace. The mount namespace
is a per-process kernel object (cloned by `clone(CLONE_NEWNS)`) that maps VFS mount
points to directory tree positions — each process group that shares a namespace sees the
same mount table.

Supported flags (subset of `MS_*`):

| Flag | Kernel constant | Effect |
|------|-----------------|--------|
| `rdonly` | `MS_RDONLY` | Filesystem is mounted read-only; the VFS will reject any write operation before passing it to the filesystem driver |
| `nosuid` | `MS_NOSUID` | The kernel ignores set-UID and set-GID bits on executables from this filesystem during `execve(2)` |
| `noexec` | `MS_NOEXEC` | The kernel rejects `execve(2)` calls for any file on this filesystem |
| `nodev` | `MS_NODEV` | Device file opens on this filesystem are denied |
| `bind` | `MS_BIND` | Bind-mount: make the subtree at `<source>` additionally visible at `<target>`; both paths remain in the namespace simultaneously |
| `remount` | `MS_REMOUNT` | Change mount options of an already-mounted filesystem in-place; `<source>` and `<fstype>` are ignored |

The `MS_BIND` flag is particularly significant: it does not copy data — it simply makes
the same `vfsmount` visible at two namespace locations, so changes are immediately seen
from both paths.

**Crate usage:**
- `libc::mount(source, target, fstype, flags, data)` — issues the `mount(2)` syscall
  with all five arguments. `rustix` does not expose the legacy `mount(2)` (it exposes
  only the new mount API); `libc` is the correct escape hatch here.
- `libc::MS_RDONLY`, `libc::MS_NOSUID`, `libc::MS_NOEXEC`, `libc::MS_NODEV`,
  `libc::MS_BIND`, `libc::MS_REMOUNT` — `MS_*` flag constants from `<sys/mount.h>`,
  combined with bitwise OR to build the `mountflags` argument.
- `std::ffi::CString` — converts Rust `&str` paths to null-terminated C strings required
  by the `mount(2)` interface.

---

### `t_umount` — [`src/bin/t_umount.rs`](src/bin/t_umount.rs)
**TLPI §14.9** | C source: [`t_umount.c`](https://man7.org/tlpi/code/online/dist/filesys/t_umount.c.html) | **[A] requires `CAP_SYS_ADMIN`**

Demonstrates `umount2(2)`, the extended unmount syscall. The kernel's `do_umount` path
looks up the mount point in the calling process's mount namespace, removes the `vfsmount`
from the namespace tree, and schedules cleanup of the underlying filesystem structures
once all references (open file descriptors, current working directories, etc.) are
released.

Supported flags:

| Flag | Kernel constant | Effect |
|------|-----------------|--------|
| `--force` | `MNT_FORCE` | Forces unmount even when the filesystem is busy. Primarily meaningful for NFS — for local filesystems the kernel may still refuse if inodes are held |
| `--detach` | `MNT_DETACH` | Lazy unmount: immediately removes the mount from the namespace (new opens on the mount point see the underlying directory), but defers final cleanup until the last process holding a reference on the old mount closes it |
| `--expire` | `MNT_EXPIRE` | Two-pass unmount: the first call marks the mount as expired; a second call with `MNT_EXPIRE` actually unmounts if no new activity occurred between the two calls. Useful for automounters |

`MNT_DETACH` is commonly used in container runtimes to safely unshare mount namespaces
without waiting for all processes to close their file descriptors on the mount.

**Crate usage:**
- `libc::umount2(target, flags)` — issues the `umount2(2)` syscall. `rustix` does not
  expose the legacy `umount2` syscall; `libc` is the correct escape hatch here.
- `libc::MNT_FORCE`, `libc::MNT_DETACH`, `libc::MNT_EXPIRE` — `MNT_*` flag constants
  from `<sys/mount.h>`.
- `std::ffi::CString` — null-terminated path for the `umount2` call.

---

### `open_tree` — [`src/bin/open_tree.rs`](src/bin/open_tree.rs)
**TLPI §14.9** | C source: [`open_tree.c`](https://man7.org/tlpi/code/online/dist/filesys/open_tree.c.html) | **[A] requires `CAP_SYS_ADMIN`** | Linux 5.2+

Demonstrates `open_tree(2)`, a building block of the new Linux mount API. The syscall
returns a file descriptor that refers to a *detached mount copy*: the kernel creates a
private, invisible clone of the mount tree rooted at the given path, including all
submounts (when `AT_RECURSIVE` is set), without making it visible anywhere in the
directory tree.

The fd returned by `open_tree` has a dual nature: it can be used like a regular directory
fd for pathname resolution (e.g. as the `dirfd` argument to `openat`), but it can also be
passed to `move_mount(2)` to atomically attach the cloned tree at a new location. This
separation of concerns — clone now, attach later — allows configuration and verification
of the mount before it becomes visible to other processes, and enables passing the fd
across process boundaries via Unix domain sockets.

With `OPEN_TREE_CLONE`: the kernel performs a deep copy of the source mount's attributes;
modifications to the clone do not affect the original. Without it, the fd is merely a
reference to the existing live mount, usable with `move_mount` to relocate it.

`AT_RECURSIVE` ensures that submounts beneath the root are included in the clone, so the
detached tree mirrors the full nested mount hierarchy of the source.

**Crate usage:**
- `rustix::mount::open_tree(dirfd, path, flags)` — safe wrapper around the `open_tree(2)`
  syscall (Linux 5.2+). Returns an `OwnedFd` that closes the kernel file descriptor when
  dropped. rustix's `mount` module covers the entire new mount API.
- `rustix::mount::OpenTreeFlags` — typed bitflag enum: `OPEN_TREE_CLONE` (create a
  private copy) and `AT_RECURSIVE` (include submounts).
- `rustix::fs::CWD` — sentinel value meaning "relative to the calling process's current
  working directory"; used as the `dirfd` argument when the path is absolute or relative
  to cwd.
- `rustix::fd::AsRawFd` — extracts the raw integer fd number for display purposes.

---

### `move_mount` — [`src/bin/move_mount.rs`](src/bin/move_mount.rs)
**TLPI §14.9** | C source: [`move_mount.c`](https://man7.org/tlpi/code/online/dist/filesys/move_mount.c.html) | **[A] requires `CAP_SYS_ADMIN`** | Linux 5.2+

Demonstrates the two-step new-API mount sequence: `open_tree(2)` to obtain a detached
mount fd, followed by `move_mount(2)` to attach it at a target path. This pattern is the
recommended way to mount in the new API because it ensures the mount is fully constructed
before it becomes visible, eliminating races inherent in the legacy monolithic `mount(2)`.

`move_mount(2)` has two distinct uses:
1. **Relocate a live mount** — move an existing, visible mount point to a new location
   in the namespace without unmounting and remounting.
2. **Attach a detached mount** — place a mount fd obtained from `open_tree` or `fsmount`
   into the tree. This is demonstrated here.

The `MOVE_MOUNT_F_EMPTY_PATH` flag signals that the source fd already identifies the
mount completely — the `from_pathname` argument must be an empty string, and the kernel
uses the fd directly without any pathname resolution. The target path (`to_pathname`) is
resolved normally relative to `to_dirfd`.

Step 1 (`open_tree`): clones the source path's mount tree into a detached fd.
Step 2 (`move_mount`): transitions that detached fd into an attached, live mount at the
target directory.

**Crate usage:**
- `rustix::mount::open_tree(dirfd, path, flags)` — see `open_tree` binary above.
- `rustix::mount::move_mount(from_dirfd, from_path, to_dirfd, to_path, flags)` — safe
  wrapper around `move_mount(2)`. When `MOVE_MOUNT_F_EMPTY_PATH` is set, `from_dirfd` is
  the detached mount fd and `from_path` must be `""`.
- `rustix::mount::MoveMountFlags` — typed bitflag enum: `MOVE_MOUNT_F_EMPTY_PATH`
  (source identified by fd, not path), `MOVE_MOUNT_T_EMPTY_PATH` (target identified by
  fd), and others for fine-grained control.
- `rustix::mount::OpenTreeFlags` — `OPEN_TREE_CLONE | AT_RECURSIVE` for the clone step.

---

### `fsopen_fsmount` — [`src/bin/fsopen_fsmount.rs`](src/bin/fsopen_fsmount.rs)
**TLPI §14.9** | C source: [`fsopen_fsmount.c`](https://man7.org/tlpi/code/online/dist/filesys/fsopen_fsmount.c.html) | **[A] requires `CAP_SYS_ADMIN`** | Linux 5.2+

Demonstrates the complete new mount API pipeline: `fsopen` + `fsconfig` + `fsmount` +
`move_mount`. This five-step sequence replaces the single monolithic `mount(2)` call with
composable, auditable stages:

```
fsopen("tmpfs")          →  context fd  (filesystem configured but not yet created)
  ↓ fsconfig_set_string      configure key=value options
  ↓ fsconfig_create          finalise: kernel creates the superblock
fsmount(ctx_fd)          →  mount fd    (detached mount, not yet in namespace)
  ↓ move_mount               attach to target path in the namespace
```

**Stage 1 — `fsopen`:** The kernel loads the named filesystem module and allocates a
`fs_context` object. The context fd is a handle to this object; it is not yet associated
with any directory entry. `FSOPEN_CLOEXEC` sets `O_CLOEXEC` on the fd, preventing
accidental inheritance across `execve(2)`.

**Stage 2 — `fsconfig_set_string`:** Sets filesystem-specific mount options as key-value
pairs. For tmpfs, `size=1m` caps the virtual memory used by the filesystem. Each
filesystem driver registers its own option parser; the kernel validates options at
`fsconfig_create` time, not at `fsconfig_set_string` time. This allows building up a
complete configuration before committing.

**Stage 3 — `fsconfig_create`:** Sends a `FSCONFIG_CMD_CREATE` command to the context.
The kernel calls the filesystem's `get_tree` callback, which creates the superblock and
transitions the context to the "created" state. After this call, `fsconfig_set_*` calls
are rejected with `EBUSY`.

**Stage 4 — `fsmount`:** Creates a detached mount from the "created" context, returning
a new file descriptor that represents an unattached mount. `FSMOUNT_CLOEXEC` sets
`O_CLOEXEC`. `MountAttrFlags::empty()` leaves mount attributes (`MOUNT_ATTR_RDONLY`,
`MOUNT_ATTR_NOSUID`, etc.) at their defaults; they could be set here instead of through
`fsconfig`, giving the caller a second opportunity to restrict the mount independently
of the filesystem's own configuration.

**Stage 5 — `move_mount`:** Attaches the detached mount fd at the target directory, as in
the `move_mount` binary above.

This pipeline enables more secure and flexible mounting than the legacy API: options can
be validated in the context phase before the mount is visible, and the mount fd can be
passed across process boundaries (e.g. to a privileged helper) before being attached.

**Crate usage:**
- `rustix::mount::fsopen(fstype, flags)` — wraps `fsopen(2)`. Returns an `OwnedFd` for
  the filesystem context.
- `rustix::mount::fsconfig_set_string(ctx_fd, key, value)` — wraps the `fsconfig(2)`
  syscall with `FSCONFIG_SET_STRING` command; sets a string-valued option on the context.
- `rustix::mount::fsconfig_create(ctx_fd)` — wraps the `fsconfig(2)` syscall with
  `FSCONFIG_CMD_CREATE`; commits the configuration and creates the filesystem superblock.
- `rustix::mount::fsmount(ctx_fd, fsmount_flags, attr_flags)` — wraps `fsmount(2)`;
  creates a detached mount fd from a created context.
- `rustix::mount::move_mount(from_dirfd, from_path, to_dirfd, to_path, flags)` — attaches
  the detached mount fd at the target path; see `move_mount` binary above.
- `rustix::mount::FsOpenFlags` — `FSOPEN_CLOEXEC`.
- `rustix::mount::FsMountFlags` — `FSMOUNT_CLOEXEC`.
- `rustix::mount::MountAttrFlags` — controls `MOUNT_ATTR_RDONLY`, `MOUNT_ATTR_NOSUID`,
  `MOUNT_ATTR_NODEV`, `MOUNT_ATTR_NOEXEC`, etc.
- `rustix::mount::MoveMountFlags` — `MOVE_MOUNT_F_EMPTY_PATH` for the attach step.

---

## Guardrail categories

| Tag | Meaning |
|-----|---------|
| `[A]` | Requires `CAP_SYS_ADMIN` or a mount namespace with sufficient privilege. Run inside a container or user+mount namespace. Gate with `TLPI_ALLOW_DESTRUCTIVE=1`. |

Binaries tagged `[A]`: `t_mount`, `t_umount`, `open_tree`, `move_mount`, `fsopen_fsmount`.

---

## Legacy vs new mount API

| Feature | Legacy (`mount(2)`) | New API (Linux 5.2+) |
|---------|--------------------|-----------------------|
| Configure before committing | No | Yes (fsconfig stages) |
| Composable / auditable | No | Yes (separate syscalls) |
| Pass mount across exec | No | Yes (fd-based) |
| Clone without attaching | No | Yes (`open_tree`) |
| Kernel support | All kernels | 5.2+ required |
| Syscalls | `mount`, `umount2` | `fsopen`, `fsconfig`, `fsmount`, `open_tree`, `move_mount` |

Both interfaces are demonstrated in this crate. The legacy API (`t_mount`, `t_umount`) is
covered first for conceptual grounding, then the new fd-based API is introduced in
increasing complexity: `open_tree` (clone only) → `move_mount` (clone + attach) →
`fsopen_fsmount` (full create + configure + attach pipeline).
