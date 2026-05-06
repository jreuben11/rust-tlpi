# inotify — inotify and fanotify (TLPI §19)

Filesystem event monitoring via two Linux kernel interfaces:

- **inotify** (`inotify_init1`, `inotify_add_watch`, `inotify_rm_watch`) — per-pathname watch API introduced in Linux 2.6.13; delivers structured events through a file descriptor read loop.
- **dnotify** (`fcntl(F_NOTIFY)`) — the older predecessor (Linux 2.4); per-directory watching via signal delivery; included here for comparison.
- **fanotify** (`fanotify_init`, `fanotify_mark`) — mount-level filesystem access notification (Linux 2.6.37+); optional permission control, process identification, and extended metadata (FID, pidfd, rename) added across Linux 5.x–6.x.

TLPI reference: Chapter 19 (§19).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI book: https://man7.org/tlpi/

---

## Binaries

### `demo_inotify` — [`src/bin/demo_inotify.rs`](src/bin/demo_inotify.rs)

**TLPI §19.1** | C source: [`demo_inotify.c`](https://man7.org/tlpi/code/online/dist/inotify/demo_inotify.c.html)

Adds an inotify watch for `IN_ALL_EVENTS` on every pathname given on the command line,
then loops printing each event. For every event it reports the watch descriptor, the
optional cookie (non-zero only for `IN_MOVED_FROM`/`IN_MOVED_TO` pairs), the decoded
event-mask flag names, and the embedded filename when present.

The inotify fd is created with `IN_NONBLOCK`. The event loop uses `poll(2)` to block
until at least one event is available, then calls `inotify::Reader::new` to drain all
buffered events in a non-blocking pass. This two-phase approach avoids the blocking
behaviour that occurs when `Reader::next` is called on a blocking fd after the internal
kernel buffer is exhausted mid-drain — the first exhausted read would block rather than
returning `EAGAIN`.

The optional `-n <loops>` flag limits the number of poll→drain cycles before exit,
enabling deterministic integration tests.

**Crate usage:**

- `rustix::fs::inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)` — wraps
  `inotify_init1(IN_CLOEXEC | IN_NONBLOCK)`. The `CLOEXEC` flag prevents the fd from
  leaking across `execve(2)`; `NONBLOCK` is required so `Reader::next` returns
  `EAGAIN` instead of blocking when the buffer is empty.
- `rustix::fs::inotify::add_watch(inot, path, WatchFlags::ALL_EVENTS)` — wraps
  `inotify_add_watch(2)`. The kernel assigns an integer watch descriptor (wd); the same
  wd appears in every event for that watched path.
- `rustix::fs::inotify::Reader::new` / `Reader::next` — safe iterator over the raw
  `inotify_event` structs packed in the kernel read buffer. Each `Event` exposes `wd()`,
  `cookie()`, `events()` (`ReadFlags` bitfield), and `file_name()` (the optional
  variable-length NUL-terminated name field padded to alignment).
- `rustix::fs::inotify::ReadFlags` — bitfield of `IN_ACCESS`, `IN_ATTRIB`,
  `IN_CLOSE_WRITE`, `IN_CLOSE_NOWRITE`, `IN_CREATE`, `IN_DELETE`, `IN_DELETE_SELF`,
  `IN_IGNORED`, `IN_ISDIR`, `IN_MODIFY`, `IN_MOVE_SELF`, `IN_MOVED_FROM`,
  `IN_MOVED_TO`, `IN_OPEN`, `IN_Q_OVERFLOW`, `IN_UNMOUNT`.
- `libc::pollfd` / `libc::poll` — used for the blocking wait because `rustix` does not
  expose a standalone `poll(2)` wrapper in its public API. The `POLLIN` event on the
  inotify fd becomes readable when at least one `inotify_event` is ready in the kernel
  buffer. `libc::poll` is called with timeout `-1` (indefinite).

---

### `inotify_dtree` — [`src/bin/inotify_dtree.rs`](src/bin/inotify_dtree.rs)

**TLPI §19 (supplement)** | C source: [`inotify_dtree.c`](https://man7.org/tlpi/code/online/dist/inotify/inotify_dtree.c.html)

Recursively watches entire directory subtrees. On startup it walks every directory
under the given root paths with `std::fs::read_dir` and calls `inotify_add_watch` on
each, storing the `wd → PathBuf` mapping in a `HashMap<i32, PathBuf>`. As events
arrive, the program:

- Detects `IN_CREATE | IN_ISDIR` (new subdirectory) and calls `watch_subtree` on it
  dynamically, so directories created after startup are also watched.
- Detects `IN_DELETE_SELF | IN_MOVE_SELF` and removes the stale entry from both the
  `HashMap` and the inotify fd with `inotify_rm_watch`.

This demonstrates the core challenge of recursive directory watching: the watch set
must be kept in sync with the live filesystem. The `rand_dtree` binary is the
corresponding load-generator.

**Crate usage:**

- `rustix::fs::inotify::add_watch(inot, dir, WatchFlags::CREATE | DELETE | DELETE_SELF | MOVE_SELF | MOVED_FROM | MOVED_TO | ONLYDIR)` — `ONLYDIR` causes the kernel to return `ENOTDIR` if the path is not a directory, providing a safety check without a separate `stat` call.
- `rustix::fs::inotify::remove_watch(inot, wd)` — wraps `inotify_rm_watch(2)`. The
  kernel delivers `IN_IGNORED` after the watch is removed; this program ignores those
  events.
- `rustix::fs::inotify::ReadFlags::intersects` — checks `DELETE_SELF | MOVE_SELF` with
  a single bitmask test.
- `libc::poll` — same blocking strategy as `demo_inotify`.

---

### `dnotify` — [`src/bin/dnotify.rs`](src/bin/dnotify.rs)

**TLPI §19 (supplement)** | C source: [`dnotify.c`](https://man7.org/tlpi/code/online/dist/inotify/dnotify.c.html)

Demonstrates the older `dnotify` interface using `fcntl(F_NOTIFY)`. Each command-line
argument is `dir[:events]` where events is a string of single-character codes. The
program opens each directory with `O_RDONLY`, installs `F_SETOWN` to direct `SIGIO` to
its own pid, chooses `SIGIO` as the notification signal via `F_SETSIG`, then arms
`F_NOTIFY`. It then calls `pause(2)` in a loop; the signal handler atomically sets
an `AtomicBool` flag via async-signal-safe `Ordering::Relaxed` store, which the main
loop reads after `pause` returns.

`dnotify` limitations versus inotify: only directories can be watched; one open fd per
watched directory must be kept; notifications do not identify which file changed; the
interface cannot be used from multi-threaded programs without careful signal masking.
`DN_MULTISHOT` is or-ed into every event mask so the watch persists after the first
notification (without it the watch is one-shot).

This binary is tagged `[C]` (signal/process operations).

**Crate usage:**

- All syscalls use `libc` directly because none of `rustix`, `nix`, or the standard
  library expose `F_NOTIFY`, `F_SETSIG`, or `DN_*` constants. The constants
  `F_NOTIFY = 1026`, `F_SETSIG = 10`, `F_SETOWN = 8`, and the `DN_*` bitmasks are
  defined as module-level constants because `libc 0.2` does not export them on x86_64.
- `libc::sigaction` — installs a plain `extern "C"` handler for `SIGIO`. `SA_SIGINFO`
  is intentionally not set; dnotify delivers `SIGIO` without the extended `siginfo_t`
  detail that inotify events carry.
- `libc::fcntl(fd, F_SETOWN, pid)` — directs `SIGIO` to this process.
- `libc::fcntl(fd, F_SETSIG, SIGIO)` — selects the signal to use. Setting this to a
  real-time signal (32–64) would queue signals rather than coalescing them.
- `libc::fcntl(fd, F_NOTIFY, mask)` — arms the watch with the given `DN_*` mask.
- `libc::pause()` — suspends until any signal is delivered; the `SIGIO` handler wakes
  it up.

---

### `rand_dtree` — [`src/bin/rand_dtree.rs`](src/bin/rand_dtree.rs)

**TLPI §19 (supplement)** | C source: [`rand_dtree.c`](https://man7.org/tlpi/code/online/dist/inotify/rand_dtree.c.html)

A directory-tree stress generator used alongside `inotify_dtree` to verify that the
recursive watch cache remains consistent under heavy churn. Each iteration picks one of
three actions based on `(i + counter) % 3`:

1. **Create** — `std::fs::create_dir` under root or a pseudo-randomly chosen existing
   subdirectory.
2. **Delete** — `std::fs::remove_dir_all` on the deepest existing directory.
3. **Rename** — `std::fs::rename` of one directory to a new name in the same parent.

A configurable `delay_ms` sleep between operations prevents the inotify event queue
from overflowing (`IN_Q_OVERFLOW`). This binary is tagged `[B]` (uses `tempfile`-style
temporary paths in tests; never hardcodes `/tmp`).

**Crate usage:**

- `std::fs::create_dir`, `remove_dir_all`, `rename` — all issue the corresponding
  `mkdir(2)`, `unlinkat(2)` (recursive), and `rename(2)` syscalls via the standard
  library. No lower-level crate is needed because the logic is purely directory
  manipulation.
- `anyhow::Context` — attaches path context to every fallible call for readable error
  messages.

---

### `fanotify_basic` — [`src/bin/fanotify_basic.rs`](src/bin/fanotify_basic.rs)

**TLPI §19 (supplement)** | C source: [`fanotify.c`](https://man7.org/tlpi/code/online/dist/inotify/fanotify.c.html)

Monitors `FAN_OPEN | FAN_CLOSE | FAN_MODIFY` on the mount point containing the given
directory. For each event it prints the event mask, the pid that triggered it, and the
full path of the accessed file reconstructed by reading the symlink
`/proc/self/fd/<n>` — the kernel opens the affected file and passes the fd in the event
metadata. Requires `CAP_SYS_ADMIN`.

Unlike inotify, fanotify marks operate at mount-point granularity (`FAN_MARK_MOUNT`),
so a single mark covers every file on that filesystem. The kernel passes an open file
descriptor in each event; the program reads the path from `/proc/self/fd/<n>` and
closes the fd after use.

**Crate usage:**

- `nix::sys::fanotify::Fanotify::init(InitFlags::FAN_CLOEXEC | FAN_CLASS_NOTIF, EventFFlags::O_RDONLY | O_LARGEFILE)` — wraps `fanotify_init(2)`. `FAN_CLASS_NOTIF` is the notification-only class (no permission decisions); `O_LARGEFILE` is required for 32-bit compatibility and is conventionally included on 64-bit as well.
- `Fanotify::mark(MarkFlags::FAN_MARK_ADD | FAN_MARK_MOUNT, MaskFlags::FAN_OPEN | FAN_CLOSE | FAN_MODIFY, None, Some(path))` — wraps `fanotify_mark(2)`. `FAN_MARK_MOUNT` watches the entire mount point; `None` for the dirfd means AT_FDCWD.
- `Fanotify::read_events()` — reads a batch of `fanotify_event_metadata` structs from
  the fanotify fd. Each `FanotifyEvent` provides `fd()` (the open file reference), `mask()`, and `pid()`.
- `ev.fd()` returns `Option<OwnedFd>` — `None` for overflow events (`FAN_Q_OVERFLOW`);
  the fd is read-only as specified by `O_RDONLY` in `fanotify_init`.

---

### `fanotify_pidfd` — [`src/bin/fanotify_pidfd.rs`](src/bin/fanotify_pidfd.rs)

**TLPI §19 (supplement)** | C source: [`fanotify_pidfd.c`](https://man7.org/tlpi/code/online/dist/inotify/fanotify_pidfd.c.html)

Extends `fanotify_basic` with `FAN_REPORT_PIDFD` (Linux 5.15+). When this flag is set
in `fanotify_init`, the kernel includes a pidfd for the process that triggered each
event instead of a plain process ID. A pidfd is a file-descriptor reference to a
process: it is not recycled when the process exits and a new process reuses the same
PID, making it safe to send signals or inspect credentials even under rapid process
churn. Requires `CAP_SYS_ADMIN` and Linux 5.15+.

**Crate usage:**

- `nix::sys::fanotify::InitFlags::FAN_REPORT_PIDFD` — the nix 0.29 `InitFlags` type
  includes this constant, so no `from_bits_retain` workaround is needed here (contrast
  with `FAN_REPORT_FID` which is absent).
- `FanotifyEvent::pid()` — when `FAN_REPORT_PIDFD` is active this field contains the
  pidfd integer rather than a process ID. The application is responsible for knowing
  which interpretation applies based on the init flags used.
- All other crate usage is identical to `fanotify_basic`.

---

### `fanotify_errors` — [`src/bin/fanotify_errors.rs`](src/bin/fanotify_errors.rs)

**TLPI §19 (supplement)** | C source: [`fanotify_errors.c`](https://man7.org/tlpi/code/online/dist/inotify/fanotify_errors.c.html)

Demonstrates `FAN_FS_ERROR` (Linux 5.16+), which delivers a notification when the
kernel detects an internal filesystem error such as a corrupted journal entry. Unlike
normal fanotify events, error events carry no open file descriptor — the kernel cannot
safely open a potentially corrupt inode. The event metadata includes the error code and
the inode/device of the affected object (reported via the FID extension).

`FAN_REPORT_FID` must be included in the `fanotify_init` flags when using
`FAN_FS_ERROR`; without it the kernel returns `EINVAL`. The mark must use
`FAN_MARK_FILESYSTEM`, not `FAN_MARK_MOUNT`.

In practice, filesystem errors are rare in normal operation. The integration test uses
`-n 0` to exit immediately after the `fanotify_init` + `fanotify_mark` sequence
succeeds, verifying API setup without waiting for a real error event. Tests use
`/dev/shm` (a tmpfs mount) rather than a directory under `/tmp`, because Docker's
default overlayfs storage driver does not support `FAN_FS_ERROR` marks and returns
`EOPNOTSUPP`.

**Crate usage:**

- `nix::sys::fanotify::InitFlags::from_bits_retain(libc::FAN_REPORT_FID)` — nix 0.29
  `InitFlags` does not define `FAN_REPORT_FID`, `FAN_REPORT_DIR_FID`, or
  `FAN_REPORT_NAME`. `from_bits_retain` preserves the raw bits even when the named
  constant is absent from the flags type, avoiding a silent zero.
- `libc::FAN_REPORT_FID` — the raw integer constant (`0x00000200`) provided by the
  `libc` crate, used only to supply the bit value to `from_bits_retain`.
- `nix::sys::fanotify::MarkFlags::FAN_MARK_FILESYSTEM` — marks the entire filesystem
  rather than a single mount point. Required for `FAN_FS_ERROR`.
- `nix::sys::fanotify::MaskFlags::FAN_FS_ERROR` — the event mask bit for filesystem
  error notifications.

---

### `fanotify_rename` — [`src/bin/fanotify_rename.rs`](src/bin/fanotify_rename.rs)

**TLPI §19 (supplement)** | C source: [`fanotify_rename.c`](https://man7.org/tlpi/code/online/dist/inotify/fanotify_rename.c.html)

Demonstrates `FAN_RENAME` (Linux 5.17+), which delivers a single atomic event
containing both the source and destination of a rename(2) call, in contrast to
inotify's separate `IN_MOVED_FROM`/`IN_MOVED_TO` events correlated by cookie.
`FAN_REPORT_TARGET_FID` can further include the target directory's FID.

This binary embodies two kernel constraints that are easy to get wrong:

1. **`FAN_RENAME` requires `FAN_MARK_FILESYSTEM`** — on Linux 6.x the kernel enforces
   that `FAN_RENAME` may only be used with filesystem-scope marks. Passing
   `FAN_MARK_MOUNT` returns `EINVAL`.
2. **Three FID flags are mandatory** — `FAN_REPORT_FID | FAN_REPORT_DIR_FID |
   FAN_REPORT_NAME` must all be present in the `fanotify_init` flags. The kernel
   returns `EINVAL` if `FAN_REPORT_NAME` is absent.
3. **`FAN_RENAME` is mutually exclusive** with `FAN_MOVED_FROM` and `FAN_MOVED_TO` in
   the same mark.

All three of the required init flags (`FAN_REPORT_FID`, `FAN_REPORT_DIR_FID`,
`FAN_REPORT_NAME`) are absent from nix 0.29's `InitFlags` type and must be supplied
via `from_bits_retain` with raw `libc` constants.

Tests use a `tempdir` rooted under `/dev/shm` because Docker's overlayfs does not
support `FAN_RENAME` marks (`EOPNOTSUPP`).

**Crate usage:**

- `InitFlags::from_bits_retain(libc::FAN_REPORT_FID | libc::FAN_REPORT_DIR_FID | libc::FAN_REPORT_NAME)` — or-ed into the known `FAN_CLOEXEC | FAN_CLASS_NOTIF` flags to preserve the three raw bit values not present in nix 0.29's enum.
- `libc::FAN_REPORT_FID` (`0x00000200`), `libc::FAN_REPORT_DIR_FID` (`0x00000400`),
  `libc::FAN_REPORT_NAME` (`0x00000800`) — raw integer constants from the `libc` crate.
- `MarkFlags::FAN_MARK_FILESYSTEM` — required for `FAN_RENAME`; `FAN_MARK_MOUNT`
  would return `EINVAL` on Linux 6.x.
- `MaskFlags::FAN_RENAME` — the single event that supersedes `FAN_MOVED_FROM` +
  `FAN_MOVED_TO` for rename tracking.

---

## Key technical notes

### inotify event layout

The kernel packs `inotify_event` structs end-to-end in the read buffer. Each struct is:

```
struct inotify_event {
    int      wd;       /* watch descriptor */
    uint32_t mask;     /* event mask */
    uint32_t cookie;   /* rename correlation cookie */
    uint32_t len;      /* length of name field (including padding) */
    char     name[];   /* optional NUL-terminated filename, padded to alignment */
};
```

`rustix::fs::inotify::Reader` handles the variable-length `name` field and alignment
padding transparently. The `cookie` field is non-zero only for `IN_MOVED_FROM` and
`IN_MOVED_TO` events; matching equal cookies from two events on different watch
descriptors identifies both ends of a rename.

### `IN_MOVED_FROM` / `IN_MOVED_TO` cookie correlation

When a file is renamed between two watched directories, inotify generates two events:
- `IN_MOVED_FROM` on the source directory with a non-zero cookie
- `IN_MOVED_TO` on the destination directory with the same cookie

If only one half arrives (because the other directory is not watched, or the event queue
overflowed), the cookie allows the application to detect the incomplete pair.
`fanotify_rename` replaces this two-event protocol with a single `FAN_RENAME` event.

### `nix 0.29` `InitFlags` pitfall for advanced fanotify features

`nix 0.29`'s `InitFlags` bitflags type omits `FAN_REPORT_FID`, `FAN_REPORT_DIR_FID`,
and `FAN_REPORT_NAME`. Calling `InitFlags::from_bits(raw)` returns `None` for unknown
bits, silently dropping them. The correct pattern is:

```rust
let flags = InitFlags::FAN_CLOEXEC
    | InitFlags::FAN_CLASS_NOTIF
    | InitFlags::from_bits_retain(libc::FAN_REPORT_FID | libc::FAN_REPORT_DIR_FID | libc::FAN_REPORT_NAME);
```

`from_bits_retain` preserves all bits regardless of whether nix knows about them.

### fanotify on overlayfs (Docker)

Docker's default storage driver is overlayfs. The overlayfs kernel module does not
implement the `fanotify` filesystem mark operations for `FAN_FS_ERROR` or `FAN_RENAME`,
returning `EOPNOTSUPP` from `fanotify_mark`. Integration tests for these two binaries
therefore use `/dev/shm` (a tmpfs mount) as the mark target, which fully supports all
fanotify operations.

### `CAP_SYS_ADMIN` requirement

All four fanotify binaries require `CAP_SYS_ADMIN`. Their integration tests are marked
`#[ignore]` and guarded by `TLPI_ALLOW_DESTRUCTIVE=1`:

```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p inotify --include-ignored
```

Run these tests in a privileged container or with `sudo`.

---

## Running the examples

```bash
# Watch a directory for all events (Ctrl-C to stop)
cargo run -p inotify --bin demo_inotify -- /tmp/test-dir

# Recursively watch a directory tree (Ctrl-C to stop)
cargo run -p inotify --bin inotify_dtree -- /tmp/test-tree

# Stress-test the recursive watcher (in a separate terminal)
cargo run -p inotify --bin rand_dtree -- /tmp/test-tree 50 20

# Legacy dnotify (watch for create + modify events)
cargo run -p inotify --bin dnotify -- /tmp/test-dir:rm

# fanotify monitor (requires CAP_SYS_ADMIN)
sudo cargo run -p inotify --bin fanotify_basic -- /

# fanotify with pidfd (requires CAP_SYS_ADMIN + Linux 5.15)
sudo cargo run -p inotify --bin fanotify_pidfd -- /

# fanotify filesystem errors (requires CAP_SYS_ADMIN + Linux 5.16)
sudo cargo run -p inotify --bin fanotify_errors -- /dev/shm

# fanotify rename events (requires CAP_SYS_ADMIN + Linux 5.17)
sudo cargo run -p inotify --bin fanotify_rename -- /dev/shm
```

## Running the tests

```bash
# Non-privileged tests (inotify + dnotify + rand_dtree)
cargo nextest run -p inotify

# All tests including fanotify (requires CAP_SYS_ADMIN, Linux 5.15+)
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p inotify --include-ignored
```
