# sysinfo — System Information (TLPI §11–12)

Intro: sysconf(3) for POSIX limits at runtime, uname(2) for kernel/machine identity, sysinfo(2) for memory/load/uptime statistics, /proc/sys/ for kernel tunables.

TLPI reference: Chapters 11–12 (§11–§12). C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `t_uname` — [`src/bin/t_uname.rs`](src/bin/t_uname.rs)

**TLPI §11.1** | C source: [`t_uname.c`](https://man7.org/tlpi/code/online/dist/sysinfo/t_uname.c.html)

`uname(2)` fills a `utsname` struct with NUL-terminated strings describing the running kernel.
The five fields — `sysname`, `nodename`, `release`, `version`, and `machine` — are the same
data shown by `uname -a`. `sysname` is always `"Linux"` on Linux; `release` contains the full
kernel version string (e.g. `"6.8.0-110-generic"`) and can be inspected at runtime to gate
feature usage (e.g. io_uring requires ≥ 5.1); `machine` returns the CPU architecture class
(`"x86_64"`, `"aarch64"`, etc.).

**Crate usage:**
- `rustix::system::uname()` — zero-copy wrapper around `uname(2)`; returns a `UtsName` struct
  whose field accessors return `&OsStr`, avoiding any heap allocation for what is a simple
  struct-fill syscall.

---

### `procfs_pidmax` — [`src/bin/procfs_pidmax.rs`](src/bin/procfs_pidmax.rs)

**TLPI §11.2** | C source: [`procfs_pidmax.c`](https://man7.org/tlpi/code/online/dist/sysinfo/procfs_pidmax.c.html)

`/proc/sys` is a writeable pseudo-filesystem that exposes kernel tunable parameters as plain
text files. Reading `/proc/sys/kernel/pid_max` returns the highest PID value the kernel will
assign to a process; writing it (as root) raises or lowers that ceiling. On 64-bit Linux the
default is 32768 (2^15); it can be raised to 4194304 (2^22) to support more concurrent
processes. After reaching the maximum, PIDs wrap around and are reused from PID 300 upward.
`/proc` is not a real filesystem — every read triggers kernel code that formats the value on
the fly; there is no backing storage.

**Crate usage:**
- `std::fs::read_to_string` — sufficient for `/proc` text files; no syscall wrapper needed
  because the kernel formats the value as plain ASCII decimal followed by a newline.

---

### `procfs_user_exe` — [`src/bin/procfs_user_exe.rs`](src/bin/procfs_user_exe.rs)

**TLPI §11.3** | C source: [`procfs_user_exe.c`](https://man7.org/tlpi/code/online/dist/sysinfo/procfs_user_exe.c.html)

Every process directory under `/proc/<pid>/` contains an `exe` symlink maintained by the
kernel in the process's `mm_struct`. It resolves to the absolute path of the executable
image and remains valid even when the underlying file has been deleted (the kernel holds
an open reference until the process exits, but appends `" (deleted)"` to the symlink target
in that case). `readlink(2)` on a `/proc` symlink returns kernel-maintained data rather than
filesystem data, making it a reliable source for process-monitoring tools, privilege audits,
and self-discovery. With no argument the binary resolves its own PID; with a PID argument it
resolves that process.

**Crate usage:**
- `std::fs::read_link` — calls `readlink(2)` internally; adequate for the single-path
  `/proc/<pid>/exe` query without needing a rustix wrapper.
- `std::process::id()` — returns the current process's PID for the no-argument self-inspect
  case.
