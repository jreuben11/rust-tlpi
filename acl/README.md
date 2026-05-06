# acl — POSIX Access Control Lists (TLPI §17)

POSIX ACLs extend the traditional Unix permission model beyond the three-class
owner/group/other (UGO) scheme. An ACL is a list of entries stored as an extended
attribute (`system.posix_acl_access`) on the inode. The three base entries
(`user::`, `group::`, `other::`) mirror the inode mode bits exactly; additional named
entries (`user:<uid>:`, `group:<gid>:`) grant per-principal permissions; and a `mask::`
entry caps the effective permissions of every non-owner entry (named users, named groups,
and the owning group). The `getfacl(1)` / `setfacl(1)` shell commands drive the same
underlying `libacl` calls used here.

TLPI reference: Chapter 17 (§17).
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
TLPI book home: <https://man7.org/tlpi/>

---

## ACL entry types

| Qualifier | POSIX tag constant | Description |
|---|---|---|
| `user::` | `ACL_USER_OBJ` | Owning user — mirrors inode `st_uid` permission bits |
| `group::` | `ACL_GROUP_OBJ` | Owning group — effective permission is `group:: & mask::` |
| `other::` | `ACL_OTHER` | All other principals — not affected by `mask::` |
| `mask::` | `ACL_MASK` | Upper bound on effective permissions of all non-owner entries |
| `user:<uid>:` | `ACL_USER` | Named user — effective permission is `entry & mask::` |
| `group:<gid>:` | `ACL_GROUP` | Named group — effective permission is `entry & mask::` |

A **minimal ACL** contains only the three base entries and is semantically equivalent to
the traditional mode bits. An **extended ACL** adds at least one named entry, and a
`mask::` entry is automatically generated or recalculated to be the union of all
group-class permissions.

**Default ACLs** (not demonstrated in these binaries, but covered in §17.6) are stored in
the `system.posix_acl_default` xattr on directories and are inherited by newly created
files and subdirectories inside that directory.

---

## `posix-acl` crate

Both binaries use the [`posix-acl`](https://crates.io/crates/posix-acl) crate, which is
a safe Rust wrapper around the `libacl` C library
([`acl(5)`](https://man7.org/linux/man-pages/man5/acl.5.html)). The key API surface used:

| Rust API | Underlying libacl call | Description |
|---|---|---|
| `PosixACL::read_acl(path)` | `acl_get_file(3)` | Read the access ACL from the `system.posix_acl_access` xattr |
| `PosixACL::write_acl(path)` | `acl_set_file(3)` | Serialise the in-memory ACL and write it back as the xattr |
| `acl.entries()` | `acl_get_entry(3)` loop | Iterate over all ACL entries |
| `acl.set(qualifier, perm)` | `acl_create_entry(3)` / `acl_set_entry(3)` | Upsert a single ACL entry |
| `Qualifier` enum | `acl_tag_t` | Maps to `ACL_USER_OBJ`, `ACL_GROUP_OBJ`, `ACL_OTHER`, `ACL_MASK`, `ACL_USER`, `ACL_GROUP` |
| `ACL_READ`, `ACL_WRITE`, `ACL_EXECUTE` constants | `ACL_READ`, `ACL_WRITE`, `ACL_EXECUTE` | Permission bit masks (values 4, 2, 1) |

The `Qualifier` enum variants are:

```
Qualifier::UserObj          → ACL_USER_OBJ   (tag type 0x01)
Qualifier::GroupObj         → ACL_GROUP_OBJ  (tag type 0x04)
Qualifier::Other            → ACL_OTHER      (tag type 0x20)
Qualifier::Mask             → ACL_MASK       (tag type 0x10)
Qualifier::User(uid: u32)   → ACL_USER       (tag type 0x02, qualifier = uid)
Qualifier::Group(gid: u32)  → ACL_GROUP      (tag type 0x08, qualifier = gid)
Qualifier::Undefined        → uninitialised library slot; skip in iteration
```

The `write_acl` call automatically recalculates the `mask::` entry to be the union of all
named-user permissions, the owning-group permission, and all named-group permissions.
This preserves the POSIX invariant that `mask::` is always `>=` any individual
group-class entry.

---

## Binaries

### `acl_view` — [`src/bin/acl_view.rs`](src/bin/acl_view.rs)

**TLPI §17.4** | C source: [`acl_view.c`](https://man7.org/tlpi/code/online/dist/acl/acl_view.c.html)

Reads and displays the POSIX ACL for one or more files in the long-text format produced by
`getfacl(1)`. Demonstrates `acl_get_file(3)` and iteration over ACL entries with
per-entry tag decoding and permission bit rendering.

**Usage:**

```
acl_view <file...>
```

**Example output:**

```
ACL for myfile.txt:
user::rw-
user:1001:r--
group::r--
mask::r--
other::r--
```

**Crate usage:**

- `PosixACL::read_acl(path)` — calls `acl_get_file(path, ACL_TYPE_ACCESS)`, which reads
  the `system.posix_acl_access` extended attribute from the inode. On filesystems without
  xattr support (e.g., `vfat`, `tmpfs` on older kernels) this returns `ENOTSUP`. The call
  returns a heap-allocated `acl_t` structure that `PosixACL` owns and drops via
  `acl_free(3)`.

- `acl.entries()` — drives an `acl_get_entry(3)` loop, returning each `ACLEntry` with
  `.qual` (the `Qualifier` enum) and `.perm` (a `u32` bitmask).

- `Qualifier` matching — the six variants are matched exhaustively; `Qualifier::Undefined`
  entries (a library artefact for uninitialised ACL slots) are skipped with `continue`.

- `ACL_READ` / `ACL_WRITE` / `ACL_EXECUTE` constants — each is tested against `.perm`
  with bitwise AND to produce the `r`/`-`, `w`/`-`, `x`/`-` permission characters.

**Key Linux behaviour illustrated:**

The `mask::` entry is only present in extended ACLs (those with at least one
`ACL_USER` or `ACL_GROUP` entry). In a minimal ACL the `group::` entry is the direct
effective permission; once a mask is added, the owning group's effective permission becomes
`group:: & mask::`. This is the most common ACL pitfall: adding a named entry
inadvertently restricts the group owner if the mask is recalculated too conservatively.

---

### `acl_update` — [`src/bin/acl_update.rs`](src/bin/acl_update.rs)

**TLPI §17.5** | C source: [`acl_update.c`](https://man7.org/tlpi/code/online/dist/acl/acl_update.c.html)

Reads the existing ACL for a file, inserts or overwrites a named-user (`ACL_USER`) entry
for a given UID, and writes the updated ACL back. Demonstrates the full read–modify–write
cycle with automatic mask recalculation on `acl_set_file(3)`.

**Usage:**

```
acl_update <file> <uid> <perms>
```

- `<uid>` — numeric user ID for the named-user entry
- `<perms>` — octal digit (`0`–`7`); e.g. `4` = read-only, `6` = read/write, `7` = rwx

**Example:**

```bash
acl_update myfile.txt 1001 6    # grant uid 1001 rw- on myfile.txt
acl_view myfile.txt              # verify
```

**Crate usage:**

- `PosixACL::read_acl(path)` — `acl_get_file(3)`, same as `acl_view`. Returns `ENODATA`
  if the file has only the minimal base ACL implied by mode bits (no xattr stored yet).
  In that case `libacl` synthesises the three base entries from the inode mode and returns
  them, so `read_acl` always succeeds on supported filesystems.

- `acl.set(Qualifier::User(uid), perm)` — calls `acl_create_entry(3)` if no entry for
  that UID exists, or `acl_set_permset(3)` / `acl_set_qualifier(3)` to overwrite if one
  already exists (upsert semantics). The in-memory ACL after this call may temporarily
  violate the POSIX invariant that `mask:: >= named_user_perm`; the library defers mask
  recalculation until `write_acl`.

- `acl.write_acl(path)` — calls `acl_valid(3)` to check structural validity, recalculates
  the `mask::` entry as the union of all group-class permissions, then calls
  `acl_set_file(path, ACL_TYPE_ACCESS)` to store the serialised ACL in the
  `system.posix_acl_access` xattr. Requires the calling process to own the file or hold
  `CAP_FOWNER`; fails with `EINVAL` if the ACL is malformed (e.g., duplicate
  `ACL_USER_OBJ` entries).

**Rust-specific notes:**

- Permissions are parsed from an octal string with `u32::from_str_radix(&s, 8)` rather
  than decimal, matching the `chmod(1)` convention used throughout TLPI examples.
- The `anyhow::Context` extension adds file-path context to every error so the user sees
  `acl_get_file /path/to/file: Permission denied` rather than a bare errno.

---

## Integration tests — `tests/integration.rs`

The integration test file exercises both binaries end-to-end using `tempfile::tempdir()`
to create an isolated temporary directory on a filesystem that is expected to support
extended attributes:

- `test_acl_view_shows_entries` — writes a file, runs `acl_view` against it, and asserts
  that the three mandatory base entries (`user::`, `group::`, `other::`) appear in stdout.

- `test_acl_update_adds_entry` — writes a file, runs `acl_update` to grant uid 0 read
  permission (`4`), asserts the success message, then runs `acl_view` to confirm the
  `user:0:` entry was persisted.

Both tests call `skip_if_no_acl_support()` which probes `PosixACL::read_acl` on the temp
directory; if it fails (e.g., the filesystem is `tmpfs` on a kernel without xattr support,
or inside a container with restricted mounts) the test exits early rather than failing.

---

## Building and running

```bash
# Build the crate
cargo build -p acl

# Run acl_view on a file
cargo run -p acl --bin acl_view -- /path/to/file

# Grant uid 1001 read+write on a file
cargo run -p acl --bin acl_update -- /path/to/file 1001 6

# Run all tests for this crate
cargo nextest run -p acl

# Lint and format checks
cargo clippy -p acl --all-targets --all-features -- -D warnings
cargo fmt --check
```

---

## Further reading

- TLPI §17 — "POSIX Access Control Lists": <https://man7.org/tlpi/>
- C source listings for Chapter 17: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>
- `acl(5)` man page: <https://man7.org/linux/man-pages/man5/acl.5.html>
- `acl_get_file(3)`: <https://man7.org/linux/man-pages/man3/acl_get_file.3.html>
- `acl_set_file(3)`: <https://man7.org/linux/man-pages/man3/acl_set_file.3.html>
- `getfacl(1)` / `setfacl(1)`: standard userspace tools for inspecting/modifying ACLs
