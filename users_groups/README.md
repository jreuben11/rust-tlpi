# users_groups — Users and Groups (TLPI §8)

Rust ports of the user and group database examples from Chapter 8 of
*The Linux Programming Interface* (Kerrisk, 2010).

Covers: `/etc/passwd` (`getpwnam_r`/`getpwuid_r`/`getpwent`), `/etc/group`
(`getgrnam_r`/`getgrgid_r`), `/etc/shadow` (`getspnam`), user/group database
iteration, and `crypt(3)` for password-hash verification.

TLPI reference: [Chapter 8 (§8)](https://man7.org/tlpi/).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Background

### `/etc/passwd` field layout

```
login:password:uid:gid:GECOS:home:shell
```

The *password* field has been `x` (or `*`) since shadow passwords were
introduced.  The real hash lives in `/etc/shadow`, readable only by root
(or members of the `shadow` group on some distros).

### NSS (Name Service Switch)

All user/group lookups go through the NSS subsystem configured in
`/etc/nsswitch.conf`.  The same `getpwnam_r` call can transparently reach
local files, LDAP, NIS, or systemd's `nss-systemd` — the program does not
need to change.

### Thread safety: `_r` vs non-reentrant variants

| Function | Thread-safe? | Why |
|---|---|---|
| `getpwnam(3)` | No | Returns a pointer into a static per-process buffer |
| `getpwnam_r(3)` | Yes | Caller-supplied buffer; no shared state |
| `getpwent(3)` | No | Maintains a static file position and buffer |
| `getpwent_r(3)` | Yes | Caller-supplied buffer |

The `nix` crate's `User::from_name` and `Group::from_name` always call the
`_r` variants and handle `ERANGE` retries internally, so the caller receives
an owned `User`/`Group` struct with no lifetime concerns.

---

## Binaries

### `ugid_functions` — [`src/bin/ugid_functions.rs`](src/bin/ugid_functions.rs)

**TLPI §8.1** | C source: [`ugid_functions.c`](https://man7.org/tlpi/code/online/dist/users_groups/ugid_functions.c.html) / `ugid_functions.h`

Demonstrates the two fundamental user/group lookups:
- name → UID/GID via `getpwnam_r(3)` / `getgrnam_r(3)`
- nix newtypes `Uid`/`Gid` as safer alternatives to raw `u32`

**Usage**

```
ugid_functions <username> [groupname]
```

**Crate usage**

- `nix::unistd::User::from_name(name)` — wraps `getpwnam_r(3)`.  Returns
  `Result<Option<User>>`: `Err` on a lookup error (e.g. NSS misconfiguration),
  `Ok(None)` when the user simply does not exist.  The nix wrapper allocates an
  appropriately-sized buffer and retries on `ERANGE` automatically, so the
  caller never manages buffer sizes.
- `nix::unistd::Group::from_name(name)` — wraps `getgrnam_r(3)`.  Same
  `Result<Option<Group>>` semantics.
- `u.uid` is `nix::unistd::Uid` — a newtype over `libc::uid_t` (`u32`).
  Passing it across function boundaries prevents mixing UIDs with GIDs or raw
  integers.

**Key kernel/libc details**

`getpwnam_r` and `getgrnam_r` are the POSIX-mandated thread-safe versions.
They write into a caller-supplied buffer rather than a static internal one,
making them safe to call simultaneously from multiple threads.  On Linux both
functions consult NSS: the lookup chain (files → LDAP → …) is controlled by
the `passwd:` and `group:` lines in `/etc/nsswitch.conf`.

---

### `t_getpwnam_r` — [`src/bin/t_getpwnam_r.rs`](src/bin/t_getpwnam_r.rs)

**TLPI §8.4** | C source: [`t_getpwnam_r.c`](https://man7.org/tlpi/code/online/dist/users_groups/t_getpwnam_r.c.html)

Focused demonstration of `getpwnam_r(3)` via the `nix` wrapper: prints every
field of the `passwd` struct for a named user.

**Usage**

```
t_getpwnam_r <username>
```

**Crate usage**

- `nix::unistd::User::from_name(name)` — wraps `getpwnam_r(3)`.  The returned
  `User` struct owns its string fields (`name: String`, `dir: PathBuf`,
  `shell: PathBuf`), so all data remains valid after the call returns.
- Fields accessed: `u.name`, `u.uid` (`Uid`), `u.gid` (`Gid`), `u.dir`
  (`PathBuf`), `u.shell` (`PathBuf`).

**Key kernel/libc details**

The C `getpwnam` (no `_r`) returns a `struct passwd *` pointing into a static
buffer.  That buffer is overwritten by every subsequent call in the same
process — including calls made by library code running on other threads.  The
`_r` form accepts a `struct passwd *result`, a `char *buf`, `size_t buflen`,
and a `struct passwd **resultp`; the caller is responsible for providing a
large-enough `buf` and retrying with a bigger buffer on `ERANGE`.  The nix
crate encapsulates this retry loop, starting with `sysconf(_SC_GETPW_R_SIZE_MAX)`
as the initial buffer size and doubling until the call succeeds.

---

### `t_getpwent` — [`src/bin/t_getpwent.rs`](src/bin/t_getpwent.rs)

**TLPI §8.3** | C source: [`t_getpwent.c`](https://man7.org/tlpi/code/online/dist/users_groups/t_getpwent.c.html)

Iterates through the entire user database using the `getpwent(3)` three-call
API and prints a tabular summary of login name, UID, GID, and home directory.

**Usage**

```
t_getpwent
```

**Crate usage**

No `nix` wrapper is available for `getpwent` iteration in nix 0.29, so this
binary calls `libc` directly:

- `libc::setpwent()` — rewinds the password database to the first entry (opens
  `/etc/passwd` if it is not already open).
- `libc::getpwent()` — returns a `*mut libc::passwd` to the next entry, or
  `null` at end-of-database.  The pointer is valid only until the next
  `getpwent` call (static internal buffer — **not thread-safe**).
- `libc::endpwent()` — closes the underlying file descriptor / NSS connection
  and releases resources.  Must always be called when iteration is complete.
- `std::ffi::CStr::from_ptr` — converts the raw C string pointers in the
  `passwd` struct (`pw_name`, `pw_dir`) to Rust `&str` values.

**Key kernel/libc details**

`getpwent` is the only standard POSIX API for enumerating all users.  It is
explicitly documented as non-reentrant: successive calls overwrite the same
static buffer, and the string fields in the returned struct become invalid
after the next call.  The `unsafe` block in this binary is annotated with a
`SAFETY` comment explaining that each pointer is read before the next
`getpwent` call.  For thread-safe full enumeration, `getpwent_r(3)` (a
Linux/glibc extension, not POSIX) should be used instead.

---

### `check_password` — [`src/bin/check_password.rs`](src/bin/check_password.rs)

**TLPI §8.3** | C source: [`check_password.c`](https://man7.org/tlpi/code/online/dist/users_groups/check_password.c.html) | Guardrail: **[C]** (reads `/etc/shadow`)

Reads the shadow password entry for a user via `getspnam(3)`, prompts for a
password (with echo disabled) using `getpass(3)`, hashes the typed password
with `crypt(3)` using the stored salt, and compares the result to the stored
hash.

Requires read access to `/etc/shadow` (typically `CAP_DAC_READ_SEARCH` or
membership in the `shadow` group on Debian/Ubuntu systems).

**Usage**

```
check_password <username>
```

**Crate usage**

Neither `nix` 0.29 nor `rustix` wraps `getspnam`, `getpass`, or `crypt`, so
this binary uses `libc` and a manual `#[link(name = "crypt")]` declaration:

- `libc::getspnam(name)` — looks up `/etc/shadow` entry; returns `*mut libc::spwd`
  pointing into a static buffer.  Returns `null` when the entry is not found
  or when the process lacks permission to read the shadow file.
- `(*spwd_ptr).sp_pwdp` — the hashed password field: a NUL-terminated string
  in `$id$rounds$salt$hash` format (e.g. `$6$rounds=5000$salt$hash` for
  SHA-512).
- `crypt(password, stored_hash)` — from `libxcrypt` (`libcrypt.so.1`) on
  modern Linux; parses the `$id$...` prefix of `stored_hash` to determine the
  algorithm, extracts the embedded salt, and returns a newly-computed hash
  string.  Passing the full stored hash as the *salt* argument is the correct
  and portable idiom.
- `getpass(prompt)` — from glibc; opens `/dev/tty` directly, disables terminal
  echo, reads one line, and returns a pointer to a static buffer.

**Key kernel/libc details**

`/etc/shadow` stores passwords as `$id$rounds$salt$hash` where `$id` selects
the hash algorithm:

| id | Algorithm |
|---|---|
| `1` | MD5 (legacy) |
| `5` | SHA-256 |
| `6` | SHA-512 |
| `y` | yescrypt (modern default on many distros) |

`crypt(3)` both selects the algorithm and extracts the salt from the `salt`
argument — passing the full stored hash is correct because `crypt` parses only
the prefix it needs.  The comparison `result == hashed` is a plain string
comparison; constant-time comparison (`crypto::subtle`) is not used here
because this is a pedagogical example — production code should use
`crypto_memcmp` or equivalent to prevent timing attacks.

`getspnam` is **not thread-safe**: it returns a pointer to a static internal
`struct spwd`.  As with `getpwnam`, a `_r` variant exists (`getspnam_r`) for
thread-safe use.

**`unsafe` invariants**

| Call | Invariant |
|---|---|
| `getspnam` | Pointer is read and all fields extracted before any other NSS call |
| `getpass` | Single-threaded; static buffer is read before next `getpass` call |
| `crypt` | Single-threaded; static return buffer is read before any re-use |

---

## Integration tests

`tests/integration.rs` exercises the three non-privileged binaries:

| Test | What it checks |
|---|---|
| `ugid_functions_known_user` | `root` → `UID 0` |
| `ugid_functions_with_groupname` | `root root` → both `UID 0` and a `GID` line |
| `ugid_functions_unknown_user` | non-existent user → `not found`, exit 0 |
| `ugid_functions_usage` | no args → non-zero exit |
| `t_getpwnam_r_root` | `root` → output contains `name=root` |
| `t_getpwent_lists_root` | full scan → output contains `root` |

`check_password` is not covered by automated tests because it requires
`/etc/shadow` read access and interactive terminal input.

---

## Building and running

```bash
# Build all binaries
cargo build -p users_groups

# Run integration tests
cargo nextest run -p users_groups

# Look up a user
cargo run -p users_groups --bin ugid_functions -- $(whoami)

# Look up a user and a group
cargo run -p users_groups --bin ugid_functions -- root root

# Detailed passwd entry for a user
cargo run -p users_groups --bin t_getpwnam_r -- root

# List all users
cargo run -p users_groups --bin t_getpwent

# Authenticate (requires shadow read permission)
sudo cargo run -p users_groups --bin check_password -- root
```
