# svipc — System V IPC Overview (TLPI §45)

System V IPC is the original Unix inter-process communication subsystem, predating POSIX
IPC by decades.  It provides three independent object types — message queues, semaphore
sets, and shared memory segments — all accessed through a common `get`/`ctl`/`op` API
pattern and identified by integer keys derived from the filesystem or by the special
constant `IPC_PRIVATE`.

Key concepts covered by this crate:

- **`ftok(3)` key generation**: combines a file's inode number, its device number, and an
  8-bit project identifier into a `key_t`.  Two processes that agree on the same pathname
  and project ID will obtain the same key and therefore the same IPC object, without any
  out-of-band coordination.
- **`IPC_CREAT | IPC_EXCL`**: the exclusive-creation idiom that detects stale objects from
  previous runs and removes them before re-creating the queue, preventing silent reuse of
  an IPC object created by an earlier (possibly crashed) server.
- **Kernel persistence**: SysV IPC objects are held in kernel memory and survive the death
  of every process that created or attached to them.  They persist until explicitly
  destroyed with `IPC_RMID` or until the system is rebooted.  Accidental persistence is
  one of the most common sources of resource leaks in programs that use SysV IPC.
- **`/proc/sysvipc/` virtual filesystem**: the three files `/proc/sysvipc/msg`,
  `/proc/sysvipc/sem`, and `/proc/sysvipc/shm` list every live SysV IPC object on the
  system, mirroring what `ipcs(1)` reports.
- **`ipcs` / `ipcrm` commands**: the standard administrative tools for listing and
  destroying SysV IPC objects from the shell.

### Why `libc` throughout

`nix` 0.29 through 0.31 has no bindings for any SysV IPC primitive: `ftok`, `msgget`,
`msgsnd`, `msgrcv`, `msgctl`, `semget`, `semop`, `semctl`, `shmget`, `shmat`, `shmdt`, or
`shmctl` are all absent (confirmed by inspecting `nix`'s `Cargo.toml` across all three
versions).  There is no maintained third-party crate that covers the full suite.  `rustix`
deliberately omits SysV IPC as a legacy API.  Therefore every call in this crate goes
directly to `libc`.

TLPI reference: [Chapter 45](https://man7.org/tlpi/) (§45).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Binaries

### `t_ftok` — [`src/bin/t_ftok.rs`](src/bin/t_ftok.rs)

**TLPI §45.2** | C source: [`t_ftok.c`](https://man7.org/tlpi/code/online/dist/svipc/t_ftok.c.html)

Demonstrates the `ftok(3)` IPC key generation algorithm.  Given a pathname and a
single-character project identifier, the program calls `ftok(3)` and then `stat(2)` to
reveal the raw inputs the kernel uses — the file's inode number, its device number, and
the low 8 bits of the project ID — alongside the resulting `key_t` in hexadecimal.

**Key technical points:**

- `ftok(3)` is defined by POSIX but its exact bit-mixing algorithm is
  implementation-defined.  On Linux/glibc the formula is:
  ```
  key = (proj_id & 0xff) << 24
      | (st_dev & 0xff) << 16
      | (st_ino & 0xffff)
  ```
  The inode field is only 16 bits wide, so two different files whose inode numbers differ
  only in the high bits will produce the same key — a collision probability that TLPI
  §45.2 discusses in detail.
- A key changes if the file is deleted and recreated (new inode), even if the path is
  identical.  Programs that rely on a stable key must therefore ensure the key file itself
  is stable.
- `IPC_PRIVATE` (value `0`) is the alternative to a `ftok`-derived key when two processes
  do not need to independently locate the same object by name.

**Crate usage:**

- `libc::ftok(path, proj_id)` — wraps the `ftok(3)` library function.  `nix` 0.29–0.31
  has no equivalent; `libc` is the only option.  Returns `key_t` (`i32` on Linux), or
  `-1` on error (file not found, permission denied).
- `libc::stat(path, &mut stat)` — `stat(2)` syscall to read `st_ino` and `st_dev` so the
  program can display the raw inputs that `ftok` consumed.  `rustix` exposes `statx`; raw
  `stat` is used here for direct correspondence with the C source.
- `libc::c_int` / `libc::key_t` — C integer types required by the `libc` API surface.

**Unit tests** (`#[cfg(test)]`):

| Test | Scenario |
|---|---|
| `test_ftok_key_existing_file_nonzero` | `ftok("/etc/passwd", 'A')` succeeds and returns a value other than `-1` |
| `test_ftok_key_nonexistent_file_is_error` | a missing path returns `Err` |
| `test_ftok_key_same_inputs_produce_same_key` | determinism: same path + proj-id always gives the same key |
| `test_ftok_key_different_proj_id_different_key` | proj-id is part of the key: `'A'` vs `'B'` yield different keys |

**Usage:**

```
t_ftok <file> <proj-id-char>
```

Example:

```
$ t_ftok /etc/passwd A
key=0x41032481  inode=0x2481  device=0x3  proj=0x41
```

---

### `svmsg_demo_server` — [`src/bin/svmsg_demo_server.rs`](src/bin/svmsg_demo_server.rs)

**TLPI §45.1** | C source: [`svmsg_demo_server.c`](https://man7.org/tlpi/code/online/dist/svipc/svmsg_demo_server.c.html)

Demonstrates the recommended server-side pattern for creating a SysV message queue with a
well-known `ftok`-derived key.  The program attempts `msgget(IPC_CREAT | IPC_EXCL)` in a
loop; if `EEXIST` is returned it removes the stale queue with `msgctl(IPC_RMID)` and
retries, ensuring the server always starts with a fresh, exclusively-owned queue.

**Key technical points:**

- **`IPC_CREAT | IPC_EXCL` pattern**: analogous to `O_CREAT | O_EXCL` for files.  Without
  `IPC_EXCL` a `msgget` call would silently return the ID of a queue created by a previous
  server run, inheriting whatever messages (and permissions) it still holds.
- **Stale queue cleanup loop**: the retry-on-`EEXIST` design is inherently racy if two
  servers start simultaneously, but it is the standard idiom documented by TLPI §45.1 for
  single-server use cases where one instance owns the well-known key.
- **Permissions `0o620`**: the queue is created `rw--w----` — the owner can read and write
  (receive messages and send replies), and the group can write (send requests).  TLPI §45
  discusses how SysV IPC permission bits mirror filesystem permission bits but apply only
  to `msgsnd`/`msgrcv` operations, not to open/close semantics.
- **Kernel persistence after `run()` returns**: the queue created here is not destroyed by
  the program.  It will remain in the kernel until `ipcrm -q <id>` or a reboot.  In a
  real server the `IPC_RMID` call would appear in a signal handler or at program exit.
  The demo intentionally omits this to illustrate kernel persistence.
- **`/proc/sysvipc/msg`**: after running this program, `cat /proc/sysvipc/msg` or `ipcs -q`
  will show the newly created queue with its ID, key, owner UID, and byte/message counts.

**Crate usage:**

- `libc::ftok(path, proj_id)` — derives the `key_t` from the key file.  The same `proj_id`
  constant (`1`) must be used by any client that wants to locate this queue.
- `libc::msgget(key, flags)` — `msgget(2)` syscall.  Creates or opens a SysV message queue.
  Flags combine `IPC_CREAT | IPC_EXCL` with the permission bits.  Returns an integer
  message queue identifier (not a file descriptor — it cannot be `select`/`poll`ed without
  additional Linux-specific mechanisms).  `nix` 0.29–0.31 has no `msgget` binding.
- `libc::msgctl(msqid, IPC_RMID, null_mut())` — `msgctl(2)` with `IPC_RMID` command.
  Destroys the queue identified by `msqid` immediately, even if processes still have the
  ID cached.  The `null` third argument is correct for `IPC_RMID` (no `msqid_ds` struct
  is read or written).  `nix` 0.29–0.31 has no `msgctl` binding.
- `libc::IPC_CREAT`, `libc::IPC_EXCL`, `libc::IPC_RMID` — the standard SysV IPC flag
  constants; defined in `<sys/ipc.h>` on Linux.
- `libc::EEXIST` — raw errno value compared against `std::io::Error::last_os_error()` to
  distinguish "queue already exists" from other `msgget` failures.

**Integration test** (`tests/integration.rs`):

The `test_svmsg_demo_server_creates_queue` test is gated with
`#[ignore = "requires SysV IPC namespace; set TLPI_ALLOW_DESTRUCTIVE=1"]` because creating
a kernel IPC object is a destructive side effect that modifies global state visible to
`ipcs(1)` and `/proc/sysvipc/msg`.  Run it explicitly with:

```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p svipc --include-ignored
```

**Usage:**

```
svmsg_demo_server <key-file>
```

Example:

```
$ svmsg_demo_server /etc/passwd
Queue created with id 3
$ ipcs -q
------ Message Queues --------
key        msqid      owner      perms      used-bytes   messages
0x01032481 3          user       620        0            0
$ ipcrm -q 3
```

---

## Tests

### Unit tests

Both binaries carry `#[cfg(test)]` modules that test only the `ftok`/key-derivation logic,
which has no destructive side effects:

```bash
cargo nextest run -p svipc
```

### Integration tests (`tests/integration.rs`)

| Test | Guard | What it checks |
|---|---|---|
| `test_t_ftok_prints_key_for_existing_file` | none | `t_ftok /etc/passwd 1` exits 0 and prints `key=` |
| `test_t_ftok_nonexistent_file_fails` | none | `t_ftok /nonexistent-zzz/file 1` exits non-zero |
| `test_svmsg_demo_server_creates_queue` | `TLPI_ALLOW_DESTRUCTIVE=1` + `#[ignore]` | `svmsg_demo_server /etc/passwd` exits 0 and prints `Queue created` |

---

## Related crates in this workspace

The `svipc` crate covers only the §45 overview material (key generation and queue
creation).  The full SysV IPC suite is split across three sibling crates, all of which
use `libc` for the same reason:

| Crate | TLPI chapters | Coverage |
|---|---|---|
| `svmsg` | §46 | `msgget`, `msgsnd`, `msgrcv`, `msgctl` — SysV message queues |
| `svsem` | §47 | `semget`, `semop`, `semctl` — SysV semaphore sets |
| `svshm` | §48 | `shmget`, `shmat`, `shmdt`, `shmctl` — SysV shared memory |

## Further reading

- TLPI Chapter 45: *System V IPC Introduction* — <https://man7.org/tlpi/>
- `ftok(3)` man page: <https://man7.org/linux/man-pages/man3/ftok.3.html>
- `msgget(2)` man page: <https://man7.org/linux/man-pages/man2/msgget.2.html>
- `msgctl(2)` man page: <https://man7.org/linux/man-pages/man2/msgctl.2.html>
- `/proc/sysvipc/` kernel documentation: <https://www.kernel.org/doc/html/latest/filesystems/proc.html>
- C source listings for Chapter 45: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
