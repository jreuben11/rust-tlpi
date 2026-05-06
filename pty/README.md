# pty — Pseudoterminals (TLPI §64)

Pseudoterminals (PTYs) are a kernel abstraction that presents a bidirectional byte stream as a terminal device. A PTY consists of a **master** fd (held by the controlling process — e.g. a terminal emulator or `sshd`) and a **slave** fd (exposed as `/dev/pts/N`, the device seen by the hosted process). Any data written to the master appears as terminal input on the slave side, and vice versa. The slave side is a full terminal: it has a line discipline, responds to `ioctl(2)` calls like `TIOCGWINSZ`/`TIOCSWINSZ` (window size), and delivers `SIGWINCH` on resize.

The POSIX four-step creation sequence is: `posix_openpt(3)` opens `/dev/ptmx` (the multiplexor device) to obtain the master fd; `grantpt(3)` adjusts slave ownership (a no-op on Linux — the kernel handles this via devpts); `unlockpt(3)` clears an internal lock flag set at open time; and `ptsname(3)` returns the slave path (`/dev/pts/N`). The slave is opened separately after this sequence.

PTYs underpin nearly every interactive terminal tool: terminal emulators (xterm, gnome-terminal), SSH sessions, `screen`/`tmux`, and recording utilities like `script(1)`. The `unbuffer` use-case exploits the fact that the C `stdio` library switches to line-buffered mode when `isatty(fd)` returns true, forcing programs that would otherwise block-buffer their output to flush after each newline.

TLPI reference: Chapter 64 (§64).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI home: https://man7.org/tlpi/

---

## Library (`src/lib.rs`)

The crate exposes two public functions used by all binaries:

### `pty_master_open() -> Result<(OwnedFd, CString)>`

Performs the complete POSIX PTY creation sequence using the `rustix::pty` module:

```
rustix::pty::openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)
rustix::pty::grantpt(&master)
rustix::pty::unlockpt(&master)
rustix::pty::ptsname(&master, Vec::new())
```

Returns an `OwnedFd` for the master (ensuring the pair is not recycled while the fd is alive) and a `CString` holding the slave path (`/dev/pts/N`).

### `pty_fork() -> Result<ForkChild>`

Extends `pty_master_open` with a `fork(2)` so that the child's stdin/stdout/stderr are all connected to the slave end of the new pty pair:

1. Opens the master with `pty_master_open`.
2. Calls `nix::unistd::fork()`.
3. In the child: closes the master fd; calls `rustix::process::setsid()` to start a new session (detaching from any existing controlling terminal); opens the slave with `O_NOCTTY` to avoid auto-assignment; calls `rustix::process::ioctl_tiocsctty` (`TIOCSCTTY`) to explicitly make the slave the controlling terminal; then calls `rustix::stdio::dup2_stdin/stdout/stderr` to redirect all three standard streams to the slave.
4. In the parent: wraps the raw master fd back into an `OwnedFd` for safe RAII lifetime management.

The `ForkChild` enum distinguishes the two sides: `ForkChild::Parent { master_fd, child_pid, slave_name }` and `ForkChild::Child`.

The master fd is temporarily disowned (`.into_raw_fd()`) before `fork` so neither side accidentally double-closes it via Rust's `Drop`. The parent immediately re-wraps it in a new `OwnedFd`; the child closes it via a raw `libc::close` call (the only `libc` usage in the library — there is no safe `rustix`/`nix` equivalent for closing a raw fd in the child without risking double-free).

**Error type**: the library uses a `thiserror`-derived `Error` enum with variants for `rustix::io::Errno` (OS errors from `rustix`) and `nix::Error` (errors from `nix` calls like `fork`).

---

## Binaries

### `pty_master_open` — [`src/bin/pty_master_open.rs`](src/bin/pty_master_open.rs)
**TLPI §64.3** | C source: [`pty_master_open.c`](https://man7.org/tlpi/code/online/dist/pty/pty_master_open.c.html)

Demonstrates the four-step POSIX PTY creation sequence in isolation. Calls `pty::pty_master_open()` (the library helper) and prints the master fd number and the slave device path.

**Crate usage:**
- `pty::pty_master_open()` — delegates to `rustix::pty::{openpt, grantpt, unlockpt, ptsname}`; see library section above for the full sequence.

**Key concepts:**
- `/dev/ptmx` is opened by `posix_openpt`; the kernel allocates the next free index N from the `devpts` filesystem and creates `/dev/pts/N` for the slave side.
- Keeping the master fd open prevents the kernel from recycling the pty pair (the pair lives as long as at least one side has an open file description).
- `NOCTTY` flag on `openpt` prevents the master itself from becoming the process's controlling terminal — only the slave should ever be a controlling terminal.
- `CLOEXEC` flag ensures the master fd is not leaked across `exec(2)`.

---

### `pty_master_open_bsd` — [`src/bin/pty_master_open_bsd.rs`](src/bin/pty_master_open_bsd.rs)
**TLPI §64.2** | C source: [`pty_master_open_bsd.c`](https://man7.org/tlpi/code/online/dist/pty/pty_master_open_bsd.c.html)

Demonstrates the pre-POSIX BSD pty allocation algorithm for historical reference. Before `posix_openpt(3)` was standardised, BSD systems allocated PTY pairs by scanning a fixed two-dimensional namespace: master devices were `/dev/pty[p-z][0-9a-f]` and the corresponding slaves were `/dev/tty[p-z][0-9a-f]`. A process iterated through masters attempting `open(2)` until one succeeded (indicating it was free).

On modern Linux the `/dev/pty[XY]` devices do not exist (the kernel exclusively uses `/dev/ptmx` + devpts), so `bsd_pty_master_open()` will find nothing and the binary prints an informational message directing the user to `pty_master_open`.

**Crate usage:**
- `rustix::fs::open(&master_path, OFlags::RDWR, Mode::empty())` — used in the scan loop; `Ok(fd)` means the master was free, `Err(_)` means it is in use or absent.

**Key concepts:**
- The namespace `/dev/pty[p-z][0-9a-f]` provides 176 possible pty pairs (11 letters × 16 digits). At the time, this was sufficient; modern systems need far more (devpts supports thousands).
- The slave corresponding to master `/dev/ptyXY` is always `/dev/ttyXY` — the naming convention encodes the pairing.
- The scan is a TOCTOU race: two processes could both see the same master as free; POSIX `posix_openpt` was designed to solve this with atomic allocation inside the kernel.

---

### `pty_fork` — [`src/bin/pty_fork.rs`](src/bin/pty_fork.rs)
**TLPI §64.5** | C source: [`pty_fork.c`](https://man7.org/tlpi/code/online/dist/pty/pty_fork.c.html)

Exercises the `pty::pty_fork()` library helper end-to-end. The child writes a greeting to stdout (which is now the slave pty), and the parent reads it back from the master fd and prints it.

**Crate usage:**
- `pty::pty_fork()` — full fork+slave-setup sequence; see library section.
- `rustix::io::read(&master_fd, &mut buf)` — reads data written by the child through the pty line discipline. Returns `Errno::IO` (`EIO`) when all slave file descriptions are closed (child has exited), which is the canonical EOF signal on PTY masters.
- `nix::sys::wait::waitpid(child_pid, None)` — reaps the child to avoid a zombie.

**Key concepts:**
- Data written to the slave side passes through the kernel's **terminal line discipline** (`N_TTY` by default) before the master sees it. In canonical mode the discipline buffers by line and performs echo; in raw mode it passes bytes immediately. This binary inherits the caller's terminal settings.
- `EIO` on `read(master_fd)` is the standard kernel signal that the slave has no more open file descriptions. The parent must check for this rather than relying on a zero-length read alone.
- Job-control signals (`SIGINT`, `SIGTSTP`) typed at the keyboard reach the child through the line discipline rather than directly, because the slave is the child's controlling terminal.

---

### `script` — [`src/bin/script.rs`](src/bin/script.rs)
**TLPI §64.6** | C source: [`script.c`](https://man7.org/tlpi/code/online/dist/pty/script.c.html) | Guardrail: `[B]` (writes a log file)

A `script(1)`-like terminal session recorder. Forks a child shell (reads `$SHELL`, defaults to `/bin/sh`) whose stdio is connected to a pty slave. The parent multiplexes between the calling terminal and the pty master using `select(2)`:

- Keystrokes from the user (stdin of the parent) are forwarded to the shell via the master.
- Output from the shell (read from the master) is both displayed on the calling terminal and appended to a log file (`typescript` by default, overridable by the first CLI argument).

The parent's terminal is placed in **raw mode** for the duration of the session so that special characters (`^C`, `^Z`, arrow keys) are forwarded verbatim to the shell rather than being interpreted by the calling terminal's line discipline.

**Crate usage:**
- `rustix::termios::tcgetattr(tty_stdin)` — saves the original terminal attributes before entering raw mode.
- `rustix::termios::Termios::make_raw()` — disables canonical mode and echo; equivalent to `cfmakeraw(3)`.
- `rustix::termios::tcsetattr(tty_stdin, OptionalActions::Flush, &raw)` — applies raw mode; `Flush` discards any pending input.
- `rustix::termios::tcsetattr(..., &orig)` — restores original attributes on exit (always called, even after errors, via the `let _ =` pattern).
- `rustix::io::read` / `rustix::io::write` — non-blocking byte-level I/O on stdin and the master fd.
- `libc::select` / `libc::FD_ZERO` / `libc::FD_SET` / `libc::FD_ISSET` — `select(2)` I/O multiplexing. `rustix` does not expose `select`; `libc` is the escape hatch here. The `unsafe fn select_read` wrapper encapsulates all `fd_set` manipulation and the raw `select` call.
- `nix::unistd::execv(&shell_cstr, &[&shell_cstr])` — execs the shell in the child; `nix` provides safe `CStr`-based wrappers around `execve(2)`.
- `nix::sys::wait::waitpid` — reaps the child shell process.

**Key concepts:**
- The parent's raw-mode terminal means `^C` sent by the user is NOT converted to `SIGINT` for the parent — it is forwarded as the byte `0x03` to the shell via the master, where the shell's own line discipline converts it to `SIGINT` for the shell's foreground process group. This is the correct behavior for a pass-through terminal.
- Terminal attribute restoration is critical: if the parent exits without restoring the terminal, the shell that launched `script` will inherit raw mode and become unusable. The `let _ = tcsetattr(...)` on the cleanup path ensures restoration even if `script_loop` returns an error.
- `EIO` on `read(master_fd)` signals that the child shell exited (all slave fds closed), terminating the multiplexer loop.
- `select(2)` with `NULL` timeout blocks indefinitely until at least one fd is readable, avoiding busy-wait polling.

---

### `unbuffer` — [`src/bin/unbuffer.rs`](src/bin/unbuffer.rs)
**TLPI §64.7** | C source: [`unbuffer.c`](https://man7.org/tlpi/code/online/dist/pty/unbuffer.c.html)

Forces a command's stdout to be line-buffered by connecting it to a pty slave. When the C `stdio` library starts up, it checks `isatty(fileno(stdout))`: if true (i.e. stdout is a terminal device), it uses line-buffered mode and flushes after each `\n`; if false (pipe, regular file), it uses fully-buffered mode (typically 4 or 8 KiB). By substituting a pty slave for the child's stdout, `isatty` returns true and the child flushes in real time.

Only stdout is redirected; stdin and stderr remain connected to the real terminal.

**Crate usage:**
- `pty::pty_master_open()` — opens the master and obtains the slave path.
- `rustix::process::setsid()` — starts a new session in the child so the slave can become its controlling terminal.
- `rustix::fs::open(slave_name, OFlags::RDWR | OFlags::NOCTTY, Mode::empty())` — opens the slave; `NOCTTY` defers controlling-terminal assignment to the explicit `TIOCSCTTY` call below.
- `rustix::process::ioctl_tiocsctty(&slave_fd)` — makes the slave the controlling terminal (`TIOCSCTTY` ioctl). Required so that job-control signals are routed correctly.
- `rustix::stdio::dup2_stdout(&slave_fd)` — redirects only stdout (fd 1) to the slave; stdin (fd 0) and stderr (fd 2) stay on the real terminal.
- `nix::unistd::fork()` — forks the process; the master fd is disowned before `fork` (`.into_raw_fd()`) and re-wrapped in `OwnedFd::from_raw_fd` in the parent, matching the pattern in `pty_fork`.
- `nix::unistd::execvp(&cmd_args[0], &argv_refs)` — executes the user-specified command in the child.
- `libc::close(master_raw)` — closes the master fd in the child after fork. The raw fd must be closed manually because `OwnedFd` was disowned before `fork` (to avoid double-close); only `libc::close` is available at the raw-fd level.
- `rustix::io::read(&master_fd, &mut buf)` — reads the child's output from the master; `EIO` signals child exit.
- `nix::sys::wait::waitpid` — reaps the child.

**Key concepts:**
- The `isatty(3)` call inside `stdio` is the mechanism exploited here. It calls `tcgetattr(fd)`, which succeeds only on terminal devices. A PTY slave is a terminal; a pipe is not.
- Only stdout is redirected. If both stdout and stderr were redirected, error messages from the child would also be captured and relayed through the pty, potentially garbling them with control sequences. Keeping stderr on the real terminal ensures errors appear immediately and unmodified.
- `TIOCSCTTY` is needed so that `SIGINT`/`SIGHUP` are delivered correctly to the child if the user's terminal closes. Without a controlling terminal the child would not receive `SIGHUP` on session leader exit.
- The `into_raw_fd` / `from_raw_fd` dance around `fork` is the standard safe Rust pattern: Rust's ownership model cannot represent the post-fork state (two processes each with a copy of the same fd), so the fd is temporarily removed from RAII control, fork runs, and each side immediately re-establishes RAII ownership or closes the fd.

---

## Syscall / crate summary

| Syscall / function | Rust binding | Binary |
|---|---|---|
| `posix_openpt(3)` → open `/dev/ptmx` | `rustix::pty::openpt` | all (via lib) |
| `grantpt(3)` — adjust slave ownership | `rustix::pty::grantpt` | all (via lib) |
| `unlockpt(3)` — clear slave lock flag | `rustix::pty::unlockpt` | all (via lib) |
| `ptsname(3)` → `/dev/pts/N` | `rustix::pty::ptsname` | all (via lib) |
| `open(2)` — open BSD master (scan) | `rustix::fs::open` | `pty_master_open_bsd` |
| `fork(2)` | `nix::unistd::fork` | `pty_fork`, `script`, `unbuffer` |
| `setsid(2)` — new session | `rustix::process::setsid` | lib (`pty_fork`), `unbuffer` |
| `open(2)` — open slave | `rustix::fs::open` | lib (`pty_fork`), `unbuffer` |
| `ioctl(TIOCSCTTY)` — set controlling terminal | `rustix::process::ioctl_tiocsctty` | lib (`pty_fork`), `unbuffer` |
| `dup2(2)` stdin/stdout/stderr | `rustix::stdio::dup2_stdin/stdout/stderr` | lib (`pty_fork`), `unbuffer` |
| `read(2)` — master fd | `rustix::io::read` | `pty_fork`, `script`, `unbuffer` |
| `write(2)` — master fd | `rustix::io::write` | `script` |
| `tcgetattr(3)` — save terminal attrs | `rustix::termios::tcgetattr` | `script` |
| `cfmakeraw(3)` — raw terminal mode | `rustix::termios::Termios::make_raw` | `script` |
| `tcsetattr(3)` — apply/restore attrs | `rustix::termios::tcsetattr` | `script` |
| `select(2)` — I/O multiplexing | `libc::select` + `FD_*` macros | `script` |
| `close(2)` — raw fd in child | `libc::close` | lib (`pty_fork`), `unbuffer` |
| `execv(2)` — exec shell | `nix::unistd::execv` | `script` |
| `execvp(2)` — exec command | `nix::unistd::execvp` | `unbuffer` |
| `waitpid(2)` — reap child | `nix::sys::wait::waitpid` | `pty_fork`, `script`, `unbuffer` |

`libc` is used only for `select(2)` fd-set manipulation (no `rustix`/`nix` equivalent) and for `close(2)` on raw fds after `fork` where the RAII wrapper has been disowned.
