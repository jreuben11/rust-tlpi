# dirs_links — Directories and Links (TLPI §18)

This crate ports the Chapter 18 example programs from "The Linux Programming Interface",
covering the core filesystem namespace primitives: hard links, symbolic links, directory
traversal, and pathname decomposition.

**Hard links** are directory entries — each is a name-to-inode mapping, and the inode's
`st_nlink` field counts them. The kernel frees the inode only when the link count reaches
zero and no process holds the file open. **Symbolic links** are a separate inode type
(`S_IFLNK`) whose data block contains a raw path string; the kernel follows them
transparently during pathname resolution, but `lstat(2)` and `readlink(2)` operate on the
symlink inode itself. **Directory iteration** (`opendir`/`readdir`) is backed by the
`getdents64(2)` syscall; Rust's `rustix::fs::Dir` and `std::fs::read_dir` each open an
independent kernel file description, making concurrent access naturally thread-safe without
the deprecated `readdir_r`. **Tree walking** (`nftw(3)`) is provided by the `walkdir`
crate, with `follow_links(false)` matching the `FTW_PHYS` flag. **Pathname decomposition**
(`dirname`/`basename`) is handled by `std::path::Path`, which embeds the same POSIX
edge-case semantics without the C in-place mutation hazard.

TLPI reference: Chapter 18. C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `bad_symlink` — [`src/bin/bad_symlink.rs`](src/bin/bad_symlink.rs)

**TLPI §18.5** | C source: [`bad_symlink.c`](https://man7.org/tlpi/code/online/dist/dirs_links/bad_symlink.c.html)

A symlink is an `S_IFLNK` inode whose data block stores the target path string. The kernel
does not validate the target at creation time — it may point to a non-existent path
(a "dangling" symlink). When a syscall follows the dangling link it gets `ENOENT`, but
`lstat(2)` — which inspects the symlink inode itself rather than following it — succeeds
regardless. This distinction is fundamental to tools like `find -type l`, which enumerate
symlinks using `lstat` rather than `stat`.

**Crate usage:**
- `rustix::fs::symlink` — calls `symlink(2)` to create an `S_IFLNK` directory entry
  without validating the target path; the kernel stores the target string verbatim.
- `rustix::fs::stat` — follows the symlink chain to the final target; returns `ENOENT` if
  any component in the chain does not exist.
- `rustix::fs::lstat` — returns metadata for the symlink inode itself; never follows the
  final pathname component, so it succeeds even for dangling links.

---

### `view_symlink` — [`src/bin/view_symlink.rs`](src/bin/view_symlink.rs)

**TLPI §18.5** | C source: [`view_symlink.c`](https://man7.org/tlpi/code/online/dist/dirs_links/view_symlink.c.html)

`readlink(2)` is the only syscall that reads the raw target string stored in a symlink
inode without following the link. Used alongside `lstat(2)`, it lets user-space tools
treat a symlink as an object rather than as a transparent alias. The `st_size` field
returned by `lstat` equals the byte length of the target path, and `st_ino` identifies the
symlink's own inode — distinct from the target's inode number.

**Crate usage:**
- `std::fs::read_link` — wraps `readlink(2)`, handling buffer-size management; returns
  the raw, unresolved target path exactly as stored in the symlink inode.
- `rustix::fs::lstat` — fetches metadata (`st_ino`, `st_size`, `st_mode`) for the symlink
  inode itself by not following the final pathname component.

---

### `t_unlink` — [`src/bin/t_unlink.rs`](src/bin/t_unlink.rs)

**TLPI §18.3** | C source: [`t_unlink.c`](https://man7.org/tlpi/code/online/dist/dirs_links/t_unlink.c.html)

A filename is just a hard link — a directory entry mapping a name to an inode number.
`link(2)` creates an additional directory entry pointing to the same inode, incrementing
`st_nlink`. `unlink(2)` removes one entry and decrements the count. The kernel defers
freeing the inode and its data blocks until `st_nlink` reaches zero and all open file
descriptions on that inode are closed. Hard links cannot span filesystem boundaries because
inode numbers are only unique within a single filesystem (`st_dev`).

**Crate usage:**
- `rustix::fs::link` — creates a new directory entry pointing to an existing inode;
  the kernel atomically increments `st_nlink` as part of the same operation.
- `rustix::fs::unlink` — removes a directory entry; the kernel frees the inode only when
  both `st_nlink` hits zero and the open-file-description count drops to zero.
- `rustix::fs::stat` — reads `st_nlink` after each `link`/`unlink` to show the
  reference count changing; both names return the same inode data.

---

### `t_dirbasename` — [`src/bin/t_dirbasename.rs`](src/bin/t_dirbasename.rs)

**TLPI §18.7** | C source: [`t_dirbasename.c`](https://man7.org/tlpi/code/online/dist/dirs_links/t_dirbasename.c.html)

The POSIX functions `dirname(3)` and `basename(3)` decompose a pathname into its directory
component and final filename component. Their C implementations may modify the input
in-place (non-reentrant, implementation-defined). `std::path::Path` provides identical
semantics through `parent()` and `file_name()`, is immutable by design, and handles the
POSIX edge cases: `"/"` has no final filename component, trailing slashes are stripped
before decomposition, and an empty string maps to `"."`.

**Crate usage:**
- `std::path::Path::parent` — equivalent to `dirname(3)`; returns `None` for bare `"/"`,
  which the program maps to `"."` to match POSIX behaviour.
- `std::path::Path::file_name` — equivalent to `basename(3)`; returns `None` for `"/"`
  (no final component after stripping the trailing slash), mapped to `"."`.

---

### `list_files` — [`src/bin/list_files.rs`](src/bin/list_files.rs)

**TLPI §18.8** | C source: [`list_files.c`](https://man7.org/tlpi/code/online/dist/dirs_links/list_files.c.html)

On Linux, a directory's data blocks contain a sequence of `dirent` records mapping
filenames to inode numbers. `opendir(3)` opens a directory stream; `readdir(3)` returns
entries one at a time via the `getdents64(2)` syscall. The entries `.` and `..` are real
hard links stored in the directory's data (`.` links to the directory's own inode, `..`
to its parent). Entry order is filesystem-dependent: ext4 uses htree (hash-tree) ordering,
tmpfs uses creation order. `rustix::fs::Dir` batches `getdents64` calls internally and
exposes an iterator, providing the same semantics as `opendir`/`readdir` without libc.

**Crate usage:**
- `rustix::fs::open` with `OFlags::RDONLY | OFlags::DIRECTORY` — the `O_DIRECTORY` flag
  causes the kernel to reject non-directories with `ENOTDIR`, preventing a confusing
  error when `getdents64` is later called on a regular file fd.
- `rustix::fs::Dir::read_from` — wraps the fd and issues batched `getdents64(2)` syscalls,
  returning one `DirEntry` at a time through an iterator; each entry carries the filename
  bytes, inode number, and (when the filesystem supports it) `d_type`.

---

### `list_files_readdir_r` — [`src/bin/list_files_readdir_r.rs`](src/bin/list_files_readdir_r.rs)

**TLPI §18.9** | C source: [`list_files_readdir_r.c`](https://man7.org/tlpi/code/online/dist/dirs_links/list_files_readdir_r.c.html)

POSIX `readdir(3)` is not thread-safe because it stores its result in a static buffer
shared across all callers on the same `DIR*`. The C solution, `readdir_r(3)`, writes
into caller-supplied storage but was deprecated in POSIX.1-2008 due to a design flaw
(the caller cannot know the maximum entry size at compile time). In Rust, the idiomatic
solution is to open a separate directory handle per thread via `std::fs::read_dir`: each
call creates an independent kernel file description with its own position and buffer,
making concurrent reads of the same directory naturally safe with no synchronisation.
This program demonstrates the pattern by spawning one thread per directory argument,
collecting and sorting names, then printing after all threads join.

**Crate usage:**
- `std::fs::read_dir` — opens a new directory file description (`getdents64` fd) per call;
  no static state is shared between threads, making this the thread-safe `readdir_r`
  equivalent without the deprecated POSIX API.
- `std::thread::spawn` — one thread per directory argument; each thread owns its
  `read_dir` iterator, so there is no data race on the underlying kernel DIR state.

---

### `file_type_stats` — [`src/bin/file_type_stats.rs`](src/bin/file_type_stats.rs)

**TLPI §18.9** | C source: [`file_type_stats.c`](https://man7.org/tlpi/code/online/dist/dirs_links/file_type_stats.c.html)

The `dirent` structure's `d_type` field (when the filesystem supports it) exposes the
file type without requiring a separate `stat(2)` call. `lstat(2)` always provides the
type via `st_mode` bits (`S_ISREG`, `S_ISDIR`, `S_ISLNK`, etc.) for filesystems that do
not populate `d_type`. This program counts entries by type across a directory tree without
following symlinks (equivalent to the `FTW_PHYS` flag in `nftw(3)`), so symlinks are
tallied as symlinks rather than as the type of their target. The "other" bucket captures
block devices, character devices, FIFOs, and Unix-domain sockets.

**Crate usage:**
- `walkdir::WalkDir` with `follow_links(false)` — equivalent to `nftw(3)` with `FTW_PHYS`;
  uses `lstat`-equivalent calls so each entry is classified as its actual inode type, not
  as the type of the symlink target.
- `walkdir::DirEntry::file_type` — returns the `FileType` bitmask populated from `d_type`
  or `lstat`; `is_file()`, `is_dir()`, and `is_symlink()` map directly to `S_ISREG`,
  `S_ISDIR`, and `S_ISLNK`.

---

### `nftw_dir_tree` — [`src/bin/nftw_dir_tree.rs`](src/bin/nftw_dir_tree.rs)

**TLPI §18.9** | C source: [`nftw_dir_tree.c`](https://man7.org/tlpi/code/online/dist/dirs_links/nftw_dir_tree.c.html)

`nftw(3)` ("file tree walk") performs a depth-first traversal of a directory tree,
invoking a callback for each entry with a type flag (`FTW_F`, `FTW_D`, `FTW_SL`, etc.)
and the current depth. The `walkdir` crate provides a direct Rust equivalent: it visits
entries in pre-order (parent directory before children, matching default `nftw` behaviour),
exposes `entry.depth()` (0 for the root, 1 for direct children), and does not follow
symlinks unless `follow_links(true)` is set (matching `FTW_PHYS`). This program prints a
visually indented tree with single-character type indicators (`d`, `l`, `f`) that
reproduce the output format of the TLPI C example.

**Crate usage:**
- `walkdir::WalkDir` — depth-first pre-order traversal with proper error propagation;
  does not follow symlinks by default, matching the `FTW_PHYS` physical-walk mode.
- `walkdir::DirEntry::depth` — zero-based depth from the root, used to compute
  indentation; equivalent to the `level` field passed to the `nftw` callback.
- `walkdir::DirEntry::file_type` — classifies each entry without following symlinks;
  `d`/`l`/`f` indicators reproduce the `typeflag` semantics of the C `nftw` callback.
