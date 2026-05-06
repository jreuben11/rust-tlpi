# cap — Capabilities (TLPI §39)

Linux capabilities split the all-or-nothing privilege of root into approximately 40
discrete units (e.g. `CAP_NET_ADMIN`, `CAP_SYS_ADMIN`, `CAP_DAC_OVERRIDE`,
`CAP_NET_BIND_SERVICE`, `CAP_SETFCAP`, `CAP_DAC_READ_SEARCH`).  Capabilities are
**per-thread**, not per-process: each thread of a multi-threaded process has its own
independent capability sets, managed by the kernel via thread IDs.  `capget(2)` /
`capset(2)` operate on TIDs, not PIDs.  A thread that drops a capability does not
affect sibling threads' sets.  Every thread holds capabilities in five sets:

| Set | Description |
|---|---|
| **Permitted (P)** | Upper bound on what a thread may ever have in Effective or Inheritable. Cannot be re-added once dropped. |
| **Effective (E)** | Active capabilities the kernel checks on each privileged operation. Must be a subset of Permitted. |
| **Inheritable (I)** | Capabilities that can be passed across an `execve(2)` by intersecting with the file's Inheritable set. |
| **Bounding (B)** | Hard ceiling; caps absent here can never enter Permitted via exec, even for root. Monotonically decreasing. |
| **Ambient (A)** | Linux 4.3+. Capabilities that survive exec of an ordinary (non-setuid, no file caps) binary. Must be in both P and I. |

Two notable `prctl(2)` controls:

- **`PR_SET_KEEPCAPS`**: normally, when a thread drops to a non-zero UID (e.g. via
  `setuid(2)` from root to an unprivileged uid), the Permitted set is cleared.
  `PR_SET_KEEPCAPS` (value 1) prevents this — the Permitted set survives the UID
  transition.  This is the mechanism used by daemons that want to start as root,
  `setuid` to an unprivileged account, and still hold specific capabilities.
  `PR_SET_KEEPCAPS` is automatically cleared on exec; it must be re-asserted in the child.

- **`PR_CAP_AMBIENT_RAISE`**: adds a capability to the Ambient set; the cap must already
  be in both Permitted and Inheritable.  See `cap_launcher` for the usage pattern.

File capabilities are stored in the `security.capability` extended attribute and let
non-setuid executables gain specific capabilities on `execve(2)`.  The kernel transformation
after exec (from `capabilities(7)`) is:

```
P'(ambient)      = (file is not setuid-root && no file caps) ? P(ambient) : 0
P'(permitted)    = (P(inheritable) & F(inheritable))
                 | (F(permitted) & P(bounding))
                 | P'(ambient)
P'(effective)    = P'(permitted)   if the file effective bit is set
                 = P'(ambient)     otherwise
P'(inheritable)  = P(inheritable)  (unchanged)
```

where `P()` is the calling process's set, `F()` is the file's set, and `'` denotes the
post-exec value.

Securebits (`SECBIT_NOROOT`, `SECBIT_NOROOT_LOCKED`, etc.) allow per-thread suppression
of the legacy "root magic" that automatically grants all capabilities to uid 0 processes.

TLPI reference: **Chapter 39** (§39).  
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html  
Book home page: https://man7.org/tlpi/

---

## Crate selection

All capability manipulation uses the [`caps`](https://docs.rs/caps) crate, which wraps the
Linux `capget(2)` / `capset(2)` syscalls and the `/proc/<pid>/status` capability fields.
Extended attribute I/O (for raw `security.capability` access) uses `rustix::fs::getxattr`
and `rustix::fs::setxattr`.  `nix::unistd::execvp` is used for the exec-after-cap-raise
pattern in `cap_launcher`.

---

## Binaries

### `cap_functions` — [`src/bin/cap_functions.rs`](src/bin/cap_functions.rs)

**TLPI §39.3** | C source: [`cap_functions.c`](https://man7.org/tlpi/code/online/dist/cap/cap_functions.c.html)

Demonstrates reading all five capability sets for the calling process using the `caps`
crate, then probing for a specific capability with `caps::has_cap`.

**`caps` crate usage:**

- `caps::read(None, CapSet::*)` — calls `capget(2)` (via the three-field
  `__user_cap_header_struct` / `__user_cap_data_struct` kernel ABI) to fetch all
  capabilities for the calling thread.  `None` means "self"; a `Some(pid)` would read
  another process via `/proc/<pid>/status`.  Returns a `CapsHashSet`.

- `caps::has_cap(None, CapSet::Permitted, Capability::CAP_NET_BIND_SERVICE)` — a
  convenience wrapper around `read` that returns `Ok(bool)`.  On Linux the kernel checks
  the Effective set when a syscall requires a privilege, so testing Permitted tells you
  whether the cap *could* be raised to Effective without calling `capset`.

- `caps::runtime::ambient_set_supported()` — probes whether the running kernel supports
  ambient capabilities (Linux 4.3, `PR_CAP_AMBIENT_IS_SET`).  Older kernels return
  `EINVAL` from the ambient `prctl(2)` operations; this query avoids the error.

**Usage:**
```
cap_functions
```

---

### `cap_text` — [`src/bin/cap_text.rs`](src/bin/cap_text.rs)

**TLPI §39.4** | C source: [`cap_text.c`](https://man7.org/tlpi/code/online/dist/cap/cap_text.c.html)

Replicates the `cap_to_text(3)` output format (e.g. `cap_net_bind_service+eip`) by
reading all five sets and for each capability present in any set, printing the name
followed by `+` and one letter per set where the cap is active:
`e` = effective, `i` = inheritable, `p` = permitted, `b` = bounding, `a` = ambient.

**`caps` crate usage:**

- `caps::read(None, CapSet::*)` — as above; called once per set.  The results are stored
  as `CapsHashSet` values and unioned to build the complete list of capabilities held
  anywhere.

- `Capability::index()` — returns the kernel capability number (0–63), used to sort the
  output in kernel-defined order matching `cap_to_text(3)`.

- `caps::runtime::ambient_set_supported()` — guards the ambient-set read; returns an
  empty set if the kernel is too old rather than propagating an error.

**Usage:**
```
cap_text
```

---

### `t_cap_get_pid` — [`src/bin/t_cap_get_pid.rs`](src/bin/t_cap_get_pid.rs) `[C]`

**TLPI §39.3** | C source: [`t_cap_get_pid.c`](https://man7.org/tlpi/code/online/dist/cap/t_cap_get_pid.c.html)

Reads the Permitted, Inheritable, and Effective capability sets of an arbitrary process
by PID.  The `[C]` guardrail reflects that a PID must be supplied as a CLI argument.

The Bounding and Ambient sets are per-thread, not accessible via `capget(2)` for other
processes; the kernel only exposes the three POSIX-defined sets in
`/proc/<pid>/status` fields `CapPrm`, `CapInh`, `CapEff`.

**`caps` crate usage:**

- `caps::read(Some(pid), CapSet::Permitted / Inheritable / Effective)` — reads
  `/proc/<pid>/status` and parses the hex bitmask in the corresponding `Cap*` line.
  Returns `ESRCH` if the PID does not exist, `EPERM` if the caller lacks
  `CAP_SYS_PTRACE` and the target is in a different user namespace.

**Usage:**
```
t_cap_get_pid <pid>
```

---

### `t_cap_get_file` — [`src/bin/t_cap_get_file.rs`](src/bin/t_cap_get_file.rs)

**TLPI §39.9** | C source: [`t_cap_get_file.c`](https://man7.org/tlpi/code/online/dist/cap/t_cap_get_file.c.html)

Reads the raw `security.capability` xattr from a file and displays it as a hex dump,
deferring full decoding to `view_cap_xattr`.  This demonstrates the `rustix` xattr API
as the lower-level alternative to `cap_get_file(3)` from libcap.

**`rustix` usage:**

- `rustix::fs::getxattr(path, "security.capability", &mut buf)` — calls the
  `getxattr(2)` syscall.  The kernel returns `ENODATA` (alias `ENOATTR`) when the file
  has no capability xattr, and `EOPNOTSUPP` on filesystems that do not support xattrs
  (e.g. `proc`, `sysfs`, some network filesystems).

**Usage:**
```
t_cap_get_file <file>
```

---

### `t_cap_set_file` — [`src/bin/t_cap_set_file.rs`](src/bin/t_cap_set_file.rs) `[A]`

**TLPI §39.9** | C source: [`t_cap_set_file.c`](https://man7.org/tlpi/code/online/dist/cap/t_cap_set_file.c.html)

Writes a hand-crafted `vfs_cap_data` v2 structure into the `security.capability` xattr
of a file, granting a specified capability in the Permitted set with the effective bit
set.  This is the raw equivalent of `setcap(8)` and is the only binary in the crate that
constructs the on-disk xattr format manually.

The `[A]` guardrail is because writing `security.capability` requires `CAP_SETFCAP` in
the Effective set (or full root).

**`vfs_cap_data` v2 wire format** (`<linux/capability.h>`):

```
offset  size  field
0       4     magic_etc  = 0x02000000 | effective_bit
4       4     data[0].perm   (lower 32 bits of Permitted bitmask)
8       4     data[0].inh    (lower 32 bits of Inheritable bitmask)
12      4     data[1].perm   (upper 32 bits of Permitted bitmask)
16      4     data[1].inh    (upper 32 bits of Inheritable bitmask)
```

Capabilities 0–31 are encoded in the `lo` words; capabilities 32–63 in the `hi` words.

**`caps` crate usage:**

- `caps::all()` — returns an iterator over every `Capability` variant known to the crate,
  used here to match a capability name supplied on the command line.

- `Capability::index()` — the kernel number (0-based) needed to position the bit in the
  correct `lo`/`hi` word.

**`rustix` usage:**

- `rustix::fs::setxattr(path, "security.capability", &vfs_cap, XattrFlags::empty())` —
  calls `setxattr(2)`.  `XattrFlags::empty()` means create-or-replace (neither
  `XATTR_CREATE` nor `XATTR_REPLACE` flag).

**Usage:**
```
t_cap_set_file <file> <cap_name>
# Example:
t_cap_set_file /usr/local/bin/myprog CAP_NET_BIND_SERVICE
```

---

### `view_cap_xattr` — [`src/bin/view_cap_xattr.rs`](src/bin/view_cap_xattr.rs)

**TLPI §39.9** | C source: [`view_cap_xattr.c`](https://man7.org/tlpi/code/online/dist/cap/view_cap_xattr.c.html)

Reads and fully decodes the `security.capability` xattr without going through libcap.
Parses the magic-number header to detect the version (v1 / v2 / v3), extracts the
Permitted and Inheritable bitmasks from both the `lo` and `hi` 32-bit words, checks
the effective flag in the magic field, and translates bitmask bits to human-readable
capability names.

v3 (`0x03000000`) is used when the filesystem reports a rootid for namespace-aware file
capabilities; the layout is identical to v2 with a 4-byte `rootid` appended.

**`caps` crate usage:**

- `caps::all()` — provides the full set of `Capability` values so the decoder can
  iterate over all known capabilities and check whether their bit is set in the decoded
  64-bit mask.

- `Capability::index()` — used to compute `1u64 << cap.index()` to test each bit position.

**`rustix` usage:**

- `rustix::fs::getxattr` — reads the raw xattr bytes; the function returns the number of
  bytes actually written into the buffer (the xattr value length).

**Usage:**
```
view_cap_xattr <file>
```

---

### `demo_file_caps` — [`src/bin/demo_file_caps.rs`](src/bin/demo_file_caps.rs) `[A]`

**TLPI §39.9** | C source: [`demo_file_caps.c`](https://man7.org/tlpi/code/online/dist/cap/demo_file_caps.c.html)

Demonstrates the file-capability inheritance transformation by printing the calling
process's Effective and Permitted sets.  When invoked with `--child`, it prints the
capability state of the exec'd child process — useful for observing that capabilities
granted via `setcap(8)` are reflected in the child's Effective set after exec.

The full kernel transformation rule (from the doc comment) is:

```
P'(permitted) = P(file_perm) ∩ P(bounding)  ∪  (P(file_inh) ∩ P(process_inh))  ∪  P(ambient)
P'(effective) = P'(permitted)     if file effective-bit is set
             = P(ambient)         otherwise
```

The `[A]` tag reflects that setting file capabilities with `setcap(8)` (required for
the demo to be meaningful) needs `CAP_SETFCAP` or root.

**`caps` crate usage:**

- `caps::read(None, CapSet::Effective / Permitted)` — displays the two sets most
  relevant to checking whether file capabilities were applied on exec.

**Usage:**
```
# First, as root, tag the binary:
setcap cap_net_bind_service+ep $(which demo_file_caps)

# Parent view (before exec):
demo_file_caps

# Child view (called internally by the parent, or directly):
demo_file_caps --child
```

---

### `cap_launcher` — [`src/bin/cap_launcher.rs`](src/bin/cap_launcher.rs) `[A]`

**TLPI §39.10** | C source: [`cap_launcher.c`](https://man7.org/tlpi/code/online/dist/cap/cap_launcher.c.html)

Demonstrates the ambient capability mechanism (Linux 4.3+): raises a named capability
into the Ambient set and then `execvp`s a command, so the child inherits the capability
even though its binary has no file capabilities and no setuid bit.

Before a capability can be raised to Ambient, it must already be in both **Permitted**
and **Inheritable** for the calling thread — the kernel enforces this constraint.  Raising
to Inheritable first (with `caps::raise` to `CapSet::Inheritable`) satisfies the
prerequisite, then `caps::raise` to `CapSet::Ambient` makes the cap survive across exec.

**`caps` crate usage:**

- `caps::raise(None, CapSet::Inheritable, cap)` — adds a single capability to the
  Inheritable set via `capset(2)`.  Fails with `EPERM` if `cap` is not in the Permitted
  set (Inheritable ⊆ Permitted is enforced by the kernel).

- `caps::raise(None, CapSet::Ambient, cap)` — uses `prctl(PR_CAP_AMBIENT, PR_CAP_AMBIENT_RAISE, cap, 0, 0)`
  under the hood.  Returns `EINVAL` on kernels older than 4.3 or if the cap is not in
  both Permitted and Inheritable.

- `caps::all()` — used to resolve the capability name string supplied on the command line
  to a `Capability` variant.

- `caps::runtime::ambient_set_supported()` — checked in the test to confirm the kernel
  supports the ambient set before attempting the raise.

**`nix` usage:**

- `nix::unistd::execvp(&cmd_cstr, &argv_refs)` — replaces the calling process image.
  After a successful exec the process is replaced; an error is the only non-`unreachable!`
  return path.

**Usage:**
```
cap_launcher <cap_name> <cmd> [args...]
# Example (must have CAP_NET_BIND_SERVICE in Permitted already):
cap_launcher CAP_NET_BIND_SERVICE /usr/local/bin/myserver --port 80
```

---

### `check_password_caps` — [`src/bin/check_password_caps.rs`](src/bin/check_password_caps.rs) `[A]`

**TLPI §39** | C source: [`check_password_caps.c`](https://man7.org/tlpi/code/online/dist/cap/check_password_caps.c.html)

Implements the **least-privilege principle**: the binary holds `CAP_DAC_READ_SEARCH` in
its Permitted set (installed via file capabilities or run as root) but keeps it out of
the Effective set at all times except the minimum window needed to open `/etc/shadow`.
The flow is:

1. Raise `CAP_DAC_READ_SEARCH` into Effective.
2. Open and parse `/etc/shadow` for the password hash.
3. Drop `CAP_DAC_READ_SEARCH` from Effective — *unconditionally*, even on error.
4. Read the password from stdin (with the sensitive capability gone).
5. Hash the input with `crypt(3)` and compare.

This pattern prevents the capability from being accidentally exercised during later
operations (e.g. network I/O, exec, signal handling) by bounding its active lifetime to
the smallest possible code region.

**`caps` crate usage:**

- `caps::raise(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH)` — calls
  `capset(2)` to activate the capability.  `EPERM` is returned if `CAP_DAC_READ_SEARCH`
  is not already in the Permitted set; the binary must have been given file capabilities
  (`setcap cap_dac_read_search+ep`) or run as root.

- `caps::drop(None, CapSet::Effective, Capability::CAP_DAC_READ_SEARCH)` — removes the
  capability from the Effective set without touching Permitted.  Called in a
  "drop unconditionally" pattern (`let _ = caps::drop(...)`) to ensure cleanup even if
  the shadow read failed.

- `caps::has_cap(None, CapSet::Permitted, Capability::CAP_DAC_READ_SEARCH)` — used in
  the test to branch on whether the capability is available, so the test passes gracefully
  in both privileged and unprivileged environments.

**`libc` usage:**

- `libc::crypt` — the `crypt(3)` function from `libxcrypt` (`libcrypt.so.1`).  Not
  available in `rustix` or `nix`; linked explicitly with `#[link(name = "crypt")]`.  The
  stored shadow hash is used as both the value to compare and the salt prefix
  (`$6$rounds=...`), which `crypt(3)` parses automatically.

**Usage:**
```
# First install file capability (requires root):
sudo setcap cap_dac_read_search+ep /path/to/check_password_caps

# Then run as non-root:
check_password_caps <username>
Password for alice: ****
Password correct
```

---

## Guardrail summary

| Binary | Guardrail | Reason |
|---|---|---|
| `t_cap_set_file` | `[A]` | Requires `CAP_SETFCAP` or root to write `security.capability` xattr |
| `demo_file_caps` | `[A]` | Meaningful only after `setcap(8)` with `CAP_SETFCAP`/root |
| `cap_launcher` | `[A]` | Raising Ambient requires the cap to be in Permitted (elevated privilege) |
| `check_password_caps` | `[A]` | Requires `CAP_DAC_READ_SEARCH` in Permitted (file caps or root) |
| `t_cap_get_pid` | `[C]` | Requires a PID argument |

Run `[A]`-tagged binaries with:
```bash
TLPI_ALLOW_DESTRUCTIVE=1 cargo nextest run -p cap --include-ignored
```

---

## Further reading

- TLPI §39: https://man7.org/tlpi/
- `capabilities(7)`: https://man7.org/linux/man-pages/man7/capabilities.7.html
- `capget(2)` / `capset(2)`: https://man7.org/linux/man-pages/man2/capget.2.html
- `setcap(8)` / `getcap(8)`: https://man7.org/linux/man-pages/man8/setcap.8.html
- `xattr(7)`: https://man7.org/linux/man-pages/man7/xattr.7.html
- `prctl(2)` PR_CAP_AMBIENT: https://man7.org/linux/man-pages/man2/prctl.2.html
- `crypt(3)`: https://man7.org/linux/man-pages/man3/crypt.3.html
- C source listings by chapter: https://man7.org/tlpi/code/online/all_files_by_chapter.html
