# xattr — Extended Attributes (TLPI §16)

Extended attributes (xattrs) are name-value pairs attached to filesystem objects (files,
directories, symlinks, and in some cases device nodes). They are stored in the inode's
extended attribute area, separate from regular file data, and are accessed through a
dedicated set of syscalls rather than normal read/write paths.

## Namespaces

The xattr name is a dot-prefixed namespace qualifier followed by an arbitrary suffix:

| Prefix | Access control |
|---|---|
| `user.*` | Any process may read; write requires filesystem write permission on the object |
| `trusted.*` | Read and write both require `CAP_SYS_ADMIN` |
| `security.*` | Used by Linux Security Modules (SELinux, AppArmor) for security contexts |
| `system.*` | Used by the kernel for POSIX ACLs (`system.posix_acl_access`, `system.posix_acl_default`) and other subsystems |

## Filesystem support

Not all filesystems support xattrs. The `user.*` namespace specifically is restricted to
regular files and directories on filesystems that explicitly enable it:

- **ext4** — supported natively
- **xfs** — supported natively
- **btrfs** — supported natively
- **tmpfs** — requires the `user_xattr` mount option (not mounted by default in many distros)
- **procfs / sysfs** — do not support xattrs

Attempting `setxattr` or `getxattr` on an unsupported filesystem returns `EOPNOTSUPP`.

## Size limits

- Attribute name: maximum 255 bytes (including the namespace prefix and dot)
- Attribute value: maximum 65,536 bytes (`XATTR_SIZE_MAX`)
- Total xattr storage per inode: typically 64 KiB on ext4 (stored in the inode's
  attribute block); exact limits are filesystem-specific

## Key syscalls

| Syscall | Description |
|---|---|
| `setxattr(2)` / `lsetxattr(2)` / `fsetxattr(2)` | Create or update an xattr value |
| `getxattr(2)` / `lgetxattr(2)` / `fgetxattr(2)` | Retrieve an xattr value |
| `listxattr(2)` / `llistxattr(2)` / `flistxattr(2)` | List all xattr names on an object |
| `removexattr(2)` / `lremovexattr(2)` / `fremovexattr(2)` | Delete an xattr |

The `l`-prefixed variants operate on symbolic links themselves (not their targets).
The `f`-prefixed variants take an open file descriptor instead of a path.

## TLPI reference

- Book: [The Linux Programming Interface](https://man7.org/tlpi/) — Chapter 16
- C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Binaries

### `t_setxattr` — [`src/bin/t_setxattr.rs`](src/bin/t_setxattr.rs)

**TLPI §16.1** | C source: [`xattr/t_setxattr.c`](https://man7.org/tlpi/code/online/dist/xattr/xattr/t_setxattr.c.html)

Demonstrates setting a `user.*` extended attribute on a file with `setxattr(2)`, then
immediately reading it back with `getxattr(2)` to verify the round-trip.

**Usage:**
```
t_setxattr <file> <name> <value>
```

**Crate usage:**

- `rustix::fs::setxattr(path, name, value, XattrFlags)` — wraps the `setxattr(2)` syscall.
  The kernel writes the value into the inode's xattr area. `XattrFlags::empty()` sets
  neither `XATTR_CREATE` (fail if exists) nor `XATTR_REPLACE` (fail if absent), so the
  operation is an unconditional upsert.

- `rustix::fs::getxattr(path, name, &mut buf)` — wraps the `getxattr(2)` syscall. Returns
  the number of bytes written into `buf`. The buffer must be large enough to hold the entire
  value; if it is too small the kernel returns `ERANGE`.

**Two-call pattern:** This binary pre-allocates a 256-byte buffer for the `getxattr` call.
The general-purpose pattern (not used here but common in `xattr_view`) is to call
`getxattr` with a zero-length buffer first to discover the required size, then allocate
and call again — the kernel returns the value length even when the buffer is too small.

**`XattrFlags` semantics:**

| Flag | Kernel behaviour |
|---|---|
| `XattrFlags::empty()` (= 0) | Create if absent, replace if present |
| `XATTR_CREATE` | Fail with `EEXIST` if the attribute already exists |
| `XATTR_REPLACE` | Fail with `ENODATA` if the attribute does not exist |

---

### `xattr_view` — [`src/bin/xattr_view.rs`](src/bin/xattr_view.rs)

**TLPI §16.2** | C source: [`xattr/xattr_view.c`](https://man7.org/tlpi/code/online/dist/xattr/xattr/xattr_view.c.html)

Lists all extended attributes on one or more files using `listxattr(2)`, then retrieves
and prints each value with `getxattr(2)`. Accepts multiple path arguments on the
command line.

**Usage:**
```
xattr_view <file> [file...]
```

**Crate usage:**

- `rustix::fs::listxattr(path, &mut buf)` — wraps the `listxattr(2)` syscall. The kernel
  writes all xattr names for the inode into `buf` as a packed sequence of
  NUL-terminated strings: `"name1\0name2\0name3\0"`. Returns the total number of bytes
  written. If the file has no extended attributes, returns 0.

- `rustix::fs::getxattr(path, name, &mut buf)` — called once per attribute name discovered
  by `listxattr`. Returns the number of bytes in the value.

**NUL-separated list parsing:** The raw byte slice `list_buf[..n]` is split on `b'\0'`
bytes and empty segments are filtered out. This correctly handles the trailing NUL after
the last name and any hypothetical empty-name edge cases:

```rust
for name_bytes in list_buf[..n].split(|&b| b == 0).filter(|s| !s.is_empty()) {
    let name = std::str::from_utf8(name_bytes).unwrap_or("(invalid)");
    // ...
}
```

**Common xattrs in practice:**

| Name | Set by |
|---|---|
| `user.comment` | User applications, arbitrary metadata |
| `security.selinux` | SELinux — file security context label |
| `security.apparmor` | AppArmor profile association |
| `system.posix_acl_access` | POSIX ACL entries (read/execute ACL) |
| `system.posix_acl_default` | POSIX ACL default entries (directory inheritance) |
| `trusted.overlay.opaque` | overlayfs — marks an opaque directory |

---

## Integration tests (`tests/integration.rs`)

The test suite uses `tempfile::tempdir()` for all filesystem interaction. Each test
gracefully skips rather than fails when the underlying filesystem does not support xattrs
(detected by `EOPNOTSUPP` in stderr), making the tests safe to run in containers on
overlayfs where `user.*` xattrs are unavailable.

| Test | What it verifies |
|---|---|
| `test_setxattr_getxattr_roundtrip` | `t_setxattr` sets an attribute and `getxattr` reads back the correct value |
| `test_xattr_view_empty` | `xattr_view` exits successfully on a file with no xattrs |
| `test_xattr_view_with_attribute` | After setting an attribute, `xattr_view` output contains both the name and value |
| `test_xattr_view_no_args_fails` | `xattr_view` exits non-zero when called with no arguments |
