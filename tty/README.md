# tty — Terminals (TLPI §62)

The `tty` crate provides Rust ports of the terminal-handling example programs from
*The Linux Programming Interface* (TLPI), Chapter 62.  All programs interact with the
kernel's TTY layer through the POSIX `termios` interface, which exposes four flag
words (`c_iflag` / `c_oflag` / `c_cflag` / `c_lflag`) and a special-character array
(`c_cc`) inside the `Termios` structure.

Key concepts covered:

- **Canonical ("cooked") mode** — the default.  The line discipline buffers input until
  the user presses Enter, provides line editing (`Backspace`, `Ctrl-U`), and echoes
  characters.  The `ICANON` flag in `c_lflag` controls this.
- **Cbreak (noncanonical) mode** — `ICANON` and `ECHO` are cleared, but `ISIG` stays
  set so `Ctrl-C` still delivers `SIGINT`.  Input is delivered one character at a time.
- **Raw mode** — all line-discipline processing is disabled: `ICANON`, `ECHO`, `ISIG`,
  `IEXTEN`, `BRKINT`, `ICRNL`, `INPCK`, `ISTRIP`, `IXON`, `PARMRK`, and `OPOST` are
  all cleared.  Used by full-screen applications such as `vim` and `less`.
- **`tcgetattr` / `tcsetattr`** — the POSIX calls for reading and writing `Termios`.
  The `OptionalActions` argument to `tcsetattr` controls when the change takes effect:
  - `TCSANOW` — immediately
  - `TCSADRAIN` — after all pending output has been transmitted
  - `TCSAFLUSH` — after pending output is transmitted *and* unread input is discarded
- **`VMIN` / `VTIME`** — noncanonical read semantics.  `VMIN=1, VTIME=0` means "block
  until at least one byte arrives"; `VMIN=0, VTIME=N` means "return after N tenths of
  a second even if no data arrived".
- **`SIGWINCH`** — the kernel delivers this signal whenever the terminal window is
  resized.  Applications query new dimensions with the `TIOCGWINSZ` ioctl
  (`tcgetwinsize` in rustix).
- **Controlling terminal and `SIGHUP`** — when the controlling terminal of a session is
  closed (e.g. the SSH connection drops), the kernel delivers `SIGHUP` to the foreground
  process group.

TLPI reference: Chapter 62 (§62).  
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>  
TLPI home: <https://man7.org/tlpi/>

---

## Library (`src/lib.rs`)

The crate exposes two public helper functions that mirror TLPI's `ttySetCbreak()` and
`ttySetRaw()` C functions from `tty_functions.c`.  Both accept any `AsFd` implementor,
save the current `Termios` snapshot, modify the settings, apply them with
`OptionalActions::Flush` (`TCSAFLUSH`), and return the saved snapshot so the caller can
restore the terminal on exit.

```
pub fn tty_set_cbreak<Fd: AsFd>(fd: Fd) -> std::io::Result<Termios>
pub fn tty_set_raw<Fd: AsFd>(fd: Fd)    -> std::io::Result<Termios>
```

Both use `rustix::termios::{tcgetattr, tcsetattr, Termios, LocalModes, InputModes,
SpecialCodeIndex, OptionalActions}` — no `libc` at all.

`tty_set_cbreak` sets the flags manually:

| Flag cleared | Flag set | Effect |
|---|---|---|
| `LocalModes::ICANON` | — | disable canonical line buffering |
| `LocalModes::ECHO` | — | suppress character echo |
| — | `LocalModes::ISIG` | keep `SIGINT`/`SIGQUIT` key delivery |
| `InputModes::ICRNL` | — | stop CR→NL translation |
| `VMIN=1, VTIME=0` | | block until ≥1 byte is ready |

`tty_set_raw` delegates to `Termios::make_raw()`, which clears all of `ICANON`, `ECHO`,
`ISIG`, `IEXTEN`, `BRKINT`, `ICRNL`, `INPCK`, `ISTRIP`, `IXON`, `PARMRK`, and `OPOST`
in one call — identical to cfmakeraw(3) behaviour.

---

## Binaries

### `tty_functions` — [`src/bin/tty_functions.rs`](src/bin/tty_functions.rs)

**TLPI §62.3** | C source: [`tty/tty_functions.c`](https://man7.org/tlpi/code/online/dist/tty/tty/tty_functions.c.html)

A thin documentation binary that prints the public API of the `tty` library crate.
Running it does not modify any terminal settings.  The interactive counterpart is
`test_tty_functions`.

**Crate usage:** none (pure `println!`).

---

### `test_tty_functions` — [`src/bin/test_tty_functions.rs`](src/bin/test_tty_functions.rs)

**TLPI §62.4** | C source: [`tty/test_tty_functions.c`](https://man7.org/tlpi/code/online/dist/tty/tty/test_tty_functions.c.html)

Demonstrates noncanonical terminal input in both raw and cbreak modes.  The binary
switches stdin to raw mode (or cbreak mode if any argument is given), then reads one
byte at a time in a tight loop, expanding control characters to `^X` notation and
printing a `*` for non-alphabetic printable input.  Pressing `q` exits cleanly.

**Linux concept:** In noncanonical mode the TTY line discipline does not accumulate
characters into a line buffer — every `read(2)` returns as soon as `VMIN` bytes (here:
1) are available, regardless of whether a newline was typed.  In cbreak mode `ISIG`
remains set so `Ctrl-C` still raises `SIGINT`, while raw mode suppresses all signal
generation.

**Key syscalls / crate usage:**

- `tty::tty_set_cbreak(stdin.as_fd())` / `tty::tty_set_raw(stdin.as_fd())` — switches
  the terminal mode; see library section above.
- `rustix::termios::tcsetattr(stdin, OptionalActions::Flush, &saved)` — restores the
  original `Termios` snapshot on exit.  `OptionalActions::Flush` (`TCSAFLUSH`) discards
  any pending unread input before applying the saved settings, preventing stray keystrokes
  from leaking into the parent shell.
- `signal_hook::low_level::register(SIGTERM, ...)` — installs a raw signal handler (using
  the `signal-hook` self-pipe trick, which is async-signal-safe) that restores the
  terminal before `process::exit(0)`.  The saved `Termios` is wrapped in `Arc` so the
  closure can own it without lifetime issues.
- `std::io::Read::read(&mut buf[0..1])` — single-byte noncanonical reads; returns
  immediately when one character is available.

**Rust implementation note:** The saved `Termios` is placed in an `Arc<Termios>` and
cloned into the signal handler closure.  This avoids a raw pointer or `static` while
keeping the signal handler lifetime independent of the stack frame.

---

### `no_echo` — [`src/bin/no_echo.rs`](src/bin/no_echo.rs)

**TLPI §62.2** | C source: [`tty/no_echo.c`](https://man7.org/tlpi/code/online/dist/tty/tty/no_echo.c.html)

Shows the standard technique for reading a password: disable `ECHO` while leaving
`ICANON` active so the user still gets full line editing, then read a line, then restore
settings.

**Linux concept:** The `ECHO` flag in `c_lflag` causes the TTY line discipline to copy
each received character back to the output side of the terminal.  Clearing it suppresses
that echo without changing any other behaviour.  Because `ICANON` is *not* cleared, the
user still benefits from `Backspace`, `Ctrl-U` (erase line), and `Ctrl-W` (erase word).

**Key syscalls / crate usage:**

- `rustix::termios::tcgetattr(stdin.as_fd())` — reads the current `Termios` into a local
  variable.  A clone is saved for later restoration.
- `t.local_modes &= !LocalModes::ECHO` — clears only the `ECHO` bit; all other local
  flags (`ICANON`, `ISIG`, `IEXTEN`, etc.) remain unchanged.
- `rustix::termios::tcsetattr(stdin, OptionalActions::Flush, &t)` — applies the modified
  settings.  `TCSAFLUSH` is used rather than `TCSANOW` so that any characters the user
  typed before the prompt appeared are discarded.
- `rustix::termios::tcsetattr(stdin, OptionalActions::Now, &saved)` — restores with
  `TCSANOW` on the way out.  Restoration is performed *before* reporting any read error
  so that a failing read never leaves the terminal in no-echo state.

**`nix` / `libc` usage:** none — `rustix::termios` covers all required calls.

---

### `new_intr` — [`src/bin/new_intr.rs`](src/bin/new_intr.rs)

**TLPI §62.1** | C source: [`tty/new_intr.c`](https://man7.org/tlpi/code/online/dist/tty/tty/new_intr.c.html)

Changes (or disables) the terminal's interrupt character (`VINTR`), which normally maps
to `Ctrl-C`.  With no argument the interrupt character is disabled by setting it to the
POSIX `_POSIX_VDISABLE` value (0 on Linux).  With an argument the character is set to
that literal character or to a numeric value parsed as decimal, hex (`0x...`), or octal
(`0...`).

**Linux concept:** The `c_cc` array in `Termios` holds the special-character bindings for
the TTY line discipline.  Indices such as `VINTR`, `VQUIT`, `VSUSP`, `VEOF`, `VEOL`,
`VERASE`, `VKILL`, `VSTART`, `VSTOP`, `VMIN`, and `VTIME` map to named positions in the
array.  Setting a slot to `_POSIX_VDISABLE` (0 on Linux) deactivates that character.
The `ISIG` flag in `c_lflag` must be set for `VINTR` and `VQUIT` to generate signals at
all; this program leaves `ISIG` untouched.

**Key syscalls / crate usage:**

- `rustix::termios::tcgetattr(stdin.as_fd())` — retrieves the current `Termios`.
- `t.special_codes[SpecialCodeIndex::VINTR] = intr_char` — indexes the `c_cc` array via
  rustix's typed `SpecialCodeIndex` enum rather than the raw `VINTR` integer constant,
  making the intent self-documenting.
- `rustix::termios::tcsetattr(stdin, OptionalActions::Flush, &t)` — applies the change.
  `TCSAFLUSH` discards queued input so that any pending `Ctrl-C` keystrokes typed before
  the call do not generate spurious `SIGINT` after the binding has changed.

**`nix` / `libc` usage:** none.

---

### `ttyname` — [`src/bin/ttyname.rs`](src/bin/ttyname.rs)

**TLPI §62 exercise** | C source: [`tty/ttyname.c`](https://man7.org/tlpi/code/online/dist/tty/tty/ttyname.c.html)

Reimplements `ttyname(3)` using the Linux-specific `/proc/self/fd/<n>` symlink instead
of the traditional approach of walking `/dev/pts` and `/dev` looking for a device with a
matching `st_rdev`.  For each of stdin, stdout, and stderr it checks whether the fd is a
terminal, then reads the symlink target with `std::fs::read_link`.

**Linux concept:** The kernel exports every open file descriptor of a process through
`/proc/self/fd/`.  Each entry is a symlink whose target is the absolute path of the
backing file (e.g. `/dev/pts/3`).  Reading this symlink is equivalent to `ttyname(3)` but
avoids the cost of iterating `/dev`.

**Key syscalls / crate usage:**

- `libc::isatty(fd)` — the POSIX `isatty(3)` function.  `rustix` does not expose a direct
  `isatty` wrapper (it uses `tcgetattr` success/failure as a proxy); using `libc::isatty`
  here is the most direct path and avoids constructing a `Termios` just to check the flag.
  The call is wrapped in an `unsafe` block with a comment explaining the safety invariant
  (any `i32` is a valid argument).
- `std::fs::read_link("/proc/self/fd/<n>")` — reads the `/proc` symlink via the standard
  library; no additional crate needed.

**`nix` / `libc` usage:**

- `libc::isatty(fd: i32) -> i32` — returns 1 if `fd` is a terminal, 0 otherwise.  Used
  because rustix has no standalone `isatty` function.

---

### `demo_SIGWINCH` — [`src/bin/demo_SIGWINCH.rs`](src/bin/demo_SIGWINCH.rs)

**TLPI §62.5** | C source: [`tty/demo_SIGWINCH.c`](https://man7.org/tlpi/code/online/dist/tty/tty/demo_SIGWINCH.c.html)

Blocks in a signal-handling loop.  Each time the user resizes the terminal window the
kernel delivers `SIGWINCH` to the foreground process.  The program wakes, calls
`tcgetwinsize` (the `TIOCGWINSZ` ioctl), and prints the new row/column dimensions.

**Linux concept:** `SIGWINCH` ("window change") is a real-time-ish signal delivered by the
kernel's TTY subsystem whenever the `ws_row` or `ws_col` fields of the `winsize` structure
change.  The `TIOCGWINSZ` ioctl (`tcgetwinsize` in rustix) returns a `Winsize` struct
containing `ws_row`, `ws_col`, `ws_xpixel`, and `ws_ypixel`.  Terminal emulators update
these fields when resized and then send `SIGWINCH` to the terminal's foreground process
group.  Applications such as `vim`, `less`, and `tmux` use this mechanism to reflow their
display.

**Key syscalls / crate usage:**

- `signal_hook::iterator::Signals::new([SIGWINCH])` — creates a `Signals` iterator backed
  by the `signal-hook` self-pipe trick.  Iterating it blocks until the next signal in the
  set arrives, then yields the signal number.  This is safe from async-signal-unsafe
  operations because the actual signal handler only writes one byte to a pipe.
- `rustix::termios::tcgetwinsize(stdin.as_fd())` — wraps the `TIOCGWINSZ` ioctl.  Returns
  a `rustix::termios::Winsize` with `ws_row` and `ws_col` fields.  Called on stdin because
  terminal window-size information is associated with the terminal file descriptor, not a
  specific stream direction.

**`nix` / `libc` usage:** none — `rustix::termios::tcgetwinsize` replaces the raw
`ioctl(fd, TIOCGWINSZ, ...)` call used in the C original.

---

## Dependency summary

| Crate | Used for |
|---|---|
| `rustix::termios` | `tcgetattr`, `tcsetattr`, `tcgetwinsize`, `Termios`, `LocalModes`, `InputModes`, `SpecialCodeIndex`, `OptionalActions` |
| `rustix::stdio` | `stdin()` — typed fd handle for stdin without `unsafe` |
| `rustix::fd::AsFd` | generic fd bounds in library functions |
| `signal-hook` | async-signal-safe `SIGTERM` and `SIGWINCH` handlers |
| `libc` | `isatty(3)` in `ttyname` (no rustix equivalent) |
| `anyhow` | top-level error propagation in `main()` |

`nix` is not used by this crate — `rustix::termios` covers the entire POSIX `termios`
API for these examples.
