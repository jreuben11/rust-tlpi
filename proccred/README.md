# proccred — Process Credentials (TLPI §9)

Every Linux process carries a set of numeric credentials that the kernel uses
for access control decisions. These credentials fall into three categories:

- **Real UID/GID** (`ruid`/`rgid`): identifies who owns the process; set at login
  from `/etc/passwd` and does not change during normal execution.
- **Effective UID/GID** (`euid`/`egid`): the credentials the kernel actually checks
  for most permission decisions — file reads/writes/executes, signal sending, and
  IPC access. Under normal circumstances `euid == ruid`, but when a process executes
  a *set-UID* binary (one whose filesystem permission bits include `S_ISUID`), the
  kernel sets `euid` to the file owner's UID for the duration of that process. This
  is the mechanism that allows `passwd(1)` to write `/etc/shadow` while running as
  an ordinary user.
- **Saved set-UID / saved set-GID** (`ssuid`/`ssgid`): a copy of the effective UID
  saved by `execve(2)` so that a privileged set-UID program can temporarily drop
  privileges (by setting `euid` to `ruid`) and later restore them (by setting `euid`
  back to `ssuid`) without requiring root throughout. The `setuid(2)`, `seteuid(2)`,
  `setresuid(2)` family of syscalls manipulate these three values.
- **Supplementary GIDs**: a list of additional group memberships (drawn from
  `/etc/group`) that the kernel checks alongside `egid` when evaluating group
  permissions. Retrieved with `getgroups(2)` and set with `setgroups(2)`.
- **Filesystem UID/GID** (Linux-specific): a fourth credential, normally equal to
  `euid`/`egid`, used exclusively for filesystem permission checks. It was introduced
  to support NFS servers that need to change filesystem identity without affecting
  signal-sending permission. Manipulated via the Linux-specific `setfsuid(2)` /
  `setfsgid(2)` syscalls (not `setuid`/`setgid`).

TLPI reference: Chapter 9 (§9) — *Process Credentials*.
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
Book home page: <https://man7.org/tlpi/>

---

## Binaries

### `idshow` — [`src/bin/idshow.rs`](src/bin/idshow.rs)

**TLPI §9.1** | C source: [`idshow.c`](https://man7.org/tlpi/code/online/dist/proccred/idshow.c.html)

Prints the full set of credentials for the calling process: real UID, effective
UID, real GID, effective GID, and the complete supplementary group list.

This program is most instructive when run as a set-UID-root executable or via
`sudo`: the effective UID will differ from the real UID, demonstrating the
privilege escalation that set-UID programs rely on. Running it as a plain user
shows `UID == EUID` and `GID == EGID`, which is the normal unprivileged state.

**Syscalls demonstrated:**

| Syscall | Purpose |
|---|---|
| `getuid(2)` | Returns the real UID — the permanent owner identity of the process |
| `geteuid(2)` | Returns the effective UID — what the kernel checks for permission decisions |
| `getgid(2)` | Returns the real GID |
| `getegid(2)` | Returns the effective GID |
| `getgroups(2)` | Returns the supplementary group list (up to `NGROUPS_MAX`, typically 65536) |

**Kernel-level semantics:**

`getuid(2)` and `getgid(2)` are pure reads of fields in the kernel's `task_struct`
(`cred->uid` and `cred->gid`). They never fail. `geteuid(2)` reads `cred->euid`,
which is set by `execve(2)` when the `S_ISUID` bit is present on the executed file,
or by explicit `setuid(2)` / `seteuid(2)` calls.

`getgroups(2)` copies the `cred->group_info` array out of kernel space. The kernel
enforces that the list length does not exceed `NGROUPS_MAX` (defined in
`<linux/limits.h>` as 65536 on current kernels). The returned list is unordered and
does not include `egid` — callers that need to check all effective groups must include
`egid` separately.

**Crate usage:**

- `rustix::process::getuid()` — thin safe wrapper around the `getuid(2)` syscall.
  Returns `rustix::process::Uid`, a typed newtype over `u32` that prevents accidental
  integer arithmetic on credential values. `getuid` is a real syscall that reads
  `task_struct->cred->uid` in the kernel; it is lightweight but does cross the
  kernel boundary.

- `rustix::process::geteuid()` — wraps `geteuid(2)`, same `Uid` newtype. Reads
  `task_struct->cred->euid`.

- `rustix::process::getgid()` — wraps `getgid(2)`, returns `rustix::process::Gid`.

- `rustix::process::getegid()` — wraps `getegid(2)`, returns `Gid`.

- `nix::unistd::getgroups()` — wraps `getgroups(2)`. Returns `Vec<nix::unistd::Gid>`,
  allocating a buffer sized for `NGROUPS_MAX` entries, then calling `getgroups(2)` to
  fill it and truncating to the actual count. `rustix` 1.x also exposes
  `rustix::process::getgroups()` returning `Vec<rustix::process::Gid>`; the source
  uses `nix` here, which returns the same underlying value wrapped in
  `nix::unistd::Gid` (a newtype over `libc::gid_t`, `u32` on Linux).

- `anyhow` — error propagation in `main()`. The `getgroups` call returns
  `nix::Error`, which is mapped into `anyhow::Error` via `.map_err(|e| anyhow::anyhow!("getgroups: {e}"))`.

**Usage:**

```
idshow
```

No arguments. Example output (running as a normal user):

```
UID=1000  EUID=1000
GID=1000  EGID=1000
Supplementary GIDs: 4, 24, 27, 30, 46, 1000
```

Example output when the binary is installed set-UID root
(`chmod u+s idshow && chown root idshow`):

```
UID=1000  EUID=0
GID=1000  EGID=1000
Supplementary GIDs: 4, 24, 27, 30, 46, 1000
```

The divergence between `UID` and `EUID` is what the kernel uses to grant elevated
permissions to `passwd(1)`, `sudo(8)`, `ping(8)`, and similar utilities.

