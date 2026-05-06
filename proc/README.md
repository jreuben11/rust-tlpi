# proc — Process Environment (TLPI §6)

A Linux process's user-space environment comprises several distinct regions: the
command-line argument vector (`argv`), the environment variable list (`environ`), the
virtual address space layout (text, data, BSS, heap, stack), process credentials, resource
limits, and the `/proc` filesystem interface to kernel data structures. Chapter 6 of TLPI
also covers non-local jumps (`setjmp`/`longjmp`) and the `volatile` qualifier's role in
making those jumps safe in C. This crate ports the Chapter 6 example programs to idiomatic
Rust, replacing the C-specific mechanisms with safe equivalents while preserving the Linux
kernel concepts they demonstrate.

TLPI reference: Chapter 6 (§6) — "Processes".
Book homepage: <https://man7.org/tlpi/>
C source listings: <https://man7.org/tlpi/code/online/all_files_by_chapter.html>

---

## Crate dependencies

| Crate | Role |
|---|---|
| `anyhow` | Error propagation in `main()` for binary crates |
| `rustix` | (imported but the Chapter 6 examples are self-contained in `std`) |
| `std::env` | `argv` access (`args()`), environment access (`vars()`, `var()`, `set_var()`, `remove_var()`) |
| `std::panic` | `catch_unwind` / `AssertUnwindSafe` — safe `setjmp`/`longjmp` analogue |
| `std::ptr::addr_of` | Take raw addresses of statics without creating references |

---

## Binaries

### `necho` — [`src/bin/necho.rs`](src/bin/necho.rs)
**TLPI §6.1** | C source: [`necho.c`](https://man7.org/tlpi/code/online/dist/proc/necho.c.html)

Prints all command-line arguments joined by a single space, with no trailing newline.

**Linux concept — `argv` and `execve(2)`:**

When the kernel starts a new process via `execve(2)`, it copies the argument strings into
the new process's stack and constructs a null-terminated array of pointers (`argv`). The
first element (`argv[0]`) is conventionally the program name. In C, `main(int argc, char
*argv[])` receives these directly. In Rust, `std::env::args()` wraps the same underlying
`argv` global, returning an iterator of owned `String` values. This binary skips `argv[0]`
(the program name) with `.skip(1)` and joins the remaining arguments, replicating the
behaviour of `/bin/echo -n`.

**Crate usage:**
- `std::env::args()` — accesses the kernel-provided `argv` array. The iterator skips the
  null terminator and decodes each pointer as a UTF-8 `String`.

---

### `display_env` — [`src/bin/display_env.rs`](src/bin/display_env.rs)
**TLPI §6.3** | C source: [`display_env.c`](https://man7.org/tlpi/code/online/dist/proc/display_env.c.html)

Iterates over all environment variables and prints each `KEY=VALUE` pair.

**Linux concept — the `environ` global and process environment:**

Every process has an environment: a null-terminated array of `char *` strings (each in
`KEY=VALUE` form) pointed to by the global `extern char **environ`. The kernel sets up this
array by copying the parent's environment during `fork(2)`, or accepting a new one from the
caller of `execve(2)`. The environment is stored in the highest area of the initial stack
segment, above `argv`. In C, `getenv(3)` performs a linear scan of this array to find a
named variable, and `extern char **environ` allows direct iteration. `std::env::vars()`
wraps this: internally it reads the `environ` pointer and decodes each entry as a pair of
Rust `String`s, making the result safe to hold across any subsequent modifications of the
environment.

**Crate usage:**
- `std::env::vars()` — yields `(String, String)` pairs decoded from `environ`, safe to
  iterate and hold because each value is heap-copied out of the volatile `environ` array.

---

### `t_getenv` — [`src/bin/t_getenv.rs`](src/bin/t_getenv.rs)
**TLPI §6.3** | C source: [`getenv.c`](https://man7.org/tlpi/code/online/dist/proc/getenv.c.html)

Looks up one or more named environment variables and prints their values.

**Linux concept — `getenv(3)` and TOCTOU thread-safety:**

`getenv(3)` performs a linear scan of the `environ` array and returns a pointer into that
array (specifically, a pointer to the value part of the matching `KEY=VALUE` string). That
returned pointer is only valid as long as no other thread calls `setenv(3)`, `unsetenv(3)`,
or `putenv(3)`, because any of those may `realloc(3)` the array, invalidating all existing
pointers. This is a classic time-of-check/time-of-use (TOCTOU) race in multi-threaded C
programs. `std::env::var()` returns an owned `String` — a heap-allocated copy of the
value — so callers hold their own copy and are immune to subsequent modifications of
`environ`. The binary also demonstrates idiomatic `Option`/`Result` handling: `var()`
returns `Err(VarError::NotPresent)` for unset variables rather than returning a null
pointer.

**Crate usage:**
- `std::env::var(name)` — wraps `getenv(3)` but copies the value out immediately,
  returning `Result<String, VarError>`. Callers retain ownership of the `String` regardless
  of what happens to `environ` afterwards.

---

### `modify_env` — [`src/bin/modify_env.rs`](src/bin/modify_env.rs)
**TLPI §6.4** | C source: [`modify_env.c`](https://man7.org/tlpi/code/online/dist/proc/modify_env.c.html)

Accepts `KEY=VALUE` arguments on the command line, calls `set_var` for each, and then
dumps the complete environment.

**Linux concept — `setenv(3)` and environment mutation:**

`setenv(3)` modifies the in-process `environ` array. If the named variable already exists,
it is overwritten (when the `overwrite` flag is non-zero); if not, a new `KEY=VALUE` string
is allocated and appended. The implementation may `realloc(3)` the `environ` pointer array
to add space. Critically, changes to `environ` are visible to child processes through
`fork(2)` (which copies the parent's address space including `environ`) and to programs
invoked via `execve(2)` (which receives the current `environ` as the third argument if the
caller uses `execvp(3)` or similar). Changes do not propagate back to the parent.

`std::env::set_var` is declared `unsafe` in Rust edition 2024 because the underlying
`setenv(3)` is not thread-safe: if two threads race — one calling `set_var` while another
calls `vars()` or `var()` — the `realloc` of the `environ` array creates a data race. This
binary is intentionally single-threaded, making the `unsafe` block sound.

**Crate usage:**
- `std::env::set_var(key, val)` (unsafe) — wraps `setenv(3)` with `overwrite=1`. Marked
  unsafe in edition 2024 due to the `environ` reallocation race with concurrent readers.
- `std::env::vars()` — dumps the complete environment after modifications.
- `anyhow::ensure!` — validates that at least one `KEY=VALUE` argument was supplied.

---

### `setenv` — [`src/bin/setenv.rs`](src/bin/setenv.rs)
**TLPI §6.4** | C source: [`setenv.c`](https://man7.org/tlpi/code/online/dist/proc/setenv.c.html)

Demonstrates the overwrite and removal semantics of `setenv(3)` / `putenv(3)` / `unsetenv(3)`.

**Linux concept — `putenv(3)` vs `setenv(3)` buffer ownership:**

`putenv(3)` differs from `setenv(3)` in one critical way: it places the caller's buffer
directly into `environ` without copying it. If the buffer is a stack variable, a subsequent
function return renders the pointer in `environ` dangling — a classic C memory-safety bug.
`setenv(3)` always copies, which is safer. `unsetenv(3)` removes a variable's entry
entirely from the `environ` array, shifting subsequent entries down.

Rust's `std::env` always copies (matching `setenv(3)` semantics), so the `putenv` buffer-
aliasing hazard cannot arise. The `remove_var` function wraps `unsetenv(3)`. After removal,
`var()` returns `Err(VarError::NotPresent)`, which `ok()` converts to `None`, printed as
`None` in the output.

**Crate usage:**
- `std::env::set_var` (unsafe, single-threaded) — `setenv(3)` with overwrite semantics.
- `std::env::remove_var` (unsafe, single-threaded) — wraps `unsetenv(3)`.
- `std::env::var` — wraps `getenv(3)`, returning an owned copy.

---

### `mem_segments` — [`src/bin/mem_segments.rs`](src/bin/mem_segments.rs)
**TLPI §6.3** | C source: [`mem_segments.c`](https://man7.org/tlpi/code/online/dist/proc/mem_segments.c.html)

Prints the virtual addresses of the five canonical process memory segments.

**Linux concept — virtual address space layout:**

The Linux kernel maps each process's virtual address space into segments with specific
roles, visible in `/proc/self/maps`:

| Segment | Contents | ELF section |
|---|---|---|
| **Text** | Executable machine code | `.text` |
| **Initialized data** | Global/static variables with non-zero initializers | `.data` |
| **BSS** | Global/static variables initialized to zero | `.bss` |
| **Heap** | Dynamic allocations (grows upward from `brk`) | — |
| **Stack** | Local variables, saved registers, return addresses (grows downward) | — |

In C, the linker exports symbols `etext`, `edata`, and `end` to mark segment boundaries.
Rust provides no equivalent linker symbols, so the binary approximates them:
- Text: a function pointer (`main as *const ()`) lies within the `.text` mapping.
- Data: `addr_of!(GLOBAL_INIT)` where `GLOBAL_INIT: i32 = 42` is a non-zero static,
  placed by the linker in `.data`.
- BSS: `addr_of!(GLOBAL_UNINIT)` where `GLOBAL_UNINIT: i32 = 0` is placed in `.bss`.
  The kernel zero-fills `.bss` at load time; the section occupies no space in the ELF file.
- Stack: `addr_of!(stack_var)` where `stack_var` is a local variable on the current stack
  frame.
- Heap: `heap_val.as_ref() as *const i32` where `heap_val = Box::new(0i32)` allocates via
  the Rust allocator, which ultimately calls `mmap(2)` or `brk(2)`.

`std::ptr::addr_of!` is used rather than `&GLOBAL as *const _` because creating a
reference requires the value to be properly aligned and not zero-sized — `addr_of!` avoids
the intermediate reference entirely.

Running `cat /proc/self/maps` alongside this binary lets you verify which address range
each printed address falls into.

**Crate usage:**
- `std::ptr::addr_of!` — forms a raw pointer to a place without creating an intermediate
  reference, avoiding potential undefined behaviour from references to uninitialized or
  potentially-aliased memory.
- `Box::new` — allocates on the heap via the global allocator (backed by `malloc(3)` /
  `mmap(2)` in the default allocator).

---

### `longjmp` — [`src/bin/longjmp.rs`](src/bin/longjmp.rs)
**TLPI §6.8** | C source: [`longjmp.c`](https://man7.org/tlpi/code/online/dist/proc/longjmp.c.html)

Demonstrates non-local jumps using `std::panic::catch_unwind` as the safe Rust analogue of
`setjmp(3)`/`longjmp(3)`.

**Linux concept — non-local gotos and stack unwinding:**

`setjmp(3)` saves the current CPU register state (program counter, stack pointer, frame
pointer, callee-saved registers) into a `jmp_buf`. A later call to `longjmp(jmp_buf, val)`
restores those registers, effectively "jumping" backwards to the `setjmp` call site across
an arbitrary number of stack frames. The frames between `setjmp` and `longjmp` are silently
abandoned — no destructors run, no `free(3)` calls happen. This is a common source of
resource leaks in C.

Rust has no safe `setjmp`/`longjmp` because they would violate the borrow checker and skip
`Drop` implementations. The idiomatic equivalent is `std::panic::catch_unwind`: the closure
body can `panic!` at any call depth, which triggers stack unwinding — a structured process
that runs every `Drop` implementation on the way back. Execution resumes after
`catch_unwind` with a `Result::Err` containing the panic payload. Unlike `longjmp`, Rust
unwinding is safe: all resources are cleaned up, and the type system prevents returning to
an invalid stack frame.

This binary recursively calls `inner(n-1)` until `n == 0`, at which point `assert!(n != 0,
...)` panics. The panic unwinds all the `inner` frames and is caught by `catch_unwind` in
`main`, which prints the panic message — the exact behaviour `longjmp` would exhibit in C.

**Crate usage:**
- `std::panic::catch_unwind(f)` — installs an unwind landing pad analogous to `setjmp`;
  returns `Ok(R)` if `f` returns normally, or `Err(Box<dyn Any>)` if `f` panicked.
- `panic!` (via `assert!`) — triggers stack unwinding analogous to `longjmp`.

---

### `bad_longjmp` — [`src/bin/bad_longjmp.rs`](src/bin/bad_longjmp.rs)
**TLPI §6.8** | C source: [`bad_longjmp.c`](https://man7.org/tlpi/code/online/dist/proc/bad_longjmp.c.html)

Shows why jumping into a dead stack frame (a function that has already returned) is
undefined behaviour in C, and how Rust's ownership model makes this class of bug impossible
to express.

**Linux concept — invalid `longjmp` target (dead stack frame):**

After a function returns, its stack frame is logically deallocated: the stack pointer is
moved back, and the memory may be reused by subsequent calls. If a C program saves a
`jmp_buf` inside a function and then calls `longjmp` to that buffer *after* the function
has returned, the CPU jumps to a stack pointer that is now inside a reused region. The
local variables of the dead frame may have been overwritten; function pointers or return
addresses stored there may have been corrupted. This is undefined behaviour and a common
attack vector (stack-smashing via crafted `longjmp` targets).

Rust's ownership and borrow-checker model makes this impossible to express: `catch_unwind`
takes a closure by value. Any state the closure captures must outlive the `catch_unwind`
call. There is no mechanism to save a "jump point" and invoke it after the enclosing
function has returned, because the function's local state would violate lifetime rules.
This binary demonstrates the contrast: `demo()` is a `const fn` with no borrows, and
`catch_unwind(demo)` simply calls it safely — the Rust compiler has statically guaranteed
that no dead-frame access can occur.

**Crate usage:**
- `std::panic::catch_unwind` — demonstrates the compile-time guarantee: closures passed to
  it must be `UnwindSafe`; borrows of data that could be invalidated by unwinding are
  rejected at compile time.

---

### `setjmp_vars` — [`src/bin/setjmp_vars.rs`](src/bin/setjmp_vars.rs)
**TLPI §6.8** | C source: [`setjmp_vars.c`](https://man7.org/tlpi/code/online/dist/proc/setjmp_vars.c.html)

Demonstrates the C `volatile` qualifier's role in preventing register-clobbering across
`longjmp`, and shows that Rust requires no equivalent annotation.

**Linux concept — register clobbering and `volatile` in C:**

The C compiler is permitted to keep local variables in CPU registers for performance. When
`longjmp(3)` restores the register file to its state at `setjmp(3)`, any changes made to
register-held variables between `setjmp` and `longjmp` are silently lost — the variable
appears to revert to its value at the `setjmp` site. The C standard requires programmers to
declare such variables `volatile`, which forces the compiler to keep them in memory (on the
stack or in a memory-mapped location) rather than in registers. Forgetting `volatile` leads
to subtle bugs where a loop counter, flag, or pointer appears to be reset after `longjmp`.

In Rust, `catch_unwind` does not restore any register file. Panicking triggers an unwind
that runs `Drop` implementations and then resumes at the `catch_unwind` boundary. Variables
in the enclosing scope (outside the closure) are held in the enclosing stack frame, which
is never "restored" — any modifications made before the panic remain visible after
`catch_unwind` returns. The `&mut counter` borrow captured inside the closure is explicitly
fenced by `AssertUnwindSafe` (a newtype wrapper that asserts the programmer has verified
the invariant), making the intent clear without any `volatile` annotation.

**Crate usage:**
- `std::panic::AssertUnwindSafe` — wraps a closure or reference to assert to the compiler
  that it is safe to use across an unwind boundary, even when the type does not
  automatically implement `UnwindSafe`. Analogous to the C programmer's decision to add
  `volatile`.
- `std::panic::catch_unwind` — catches the panic without restoring the register file,
  preserving all mutations to variables in outer scopes.

---

## Architecture notes

### No `rustix` syscalls in this chapter

Chapter 6 of TLPI focuses on user-space process environment mechanisms. All of the
underlying C functions (`getenv`, `setenv`, `setjmp`, `longjmp`) are implemented in glibc
as library functions, not direct kernel syscalls. Accordingly, this crate does not need
`rustix` beyond what the workspace already imports. The `rustix` entry in `Cargo.toml` is
present as a workspace dependency for consistency, but none of the binaries use it directly.

### `unsafe` discipline

Two binaries (`modify_env`, `setenv`) call `std::env::set_var` and `std::env::remove_var`
inside `unsafe` blocks. This is required by Rust edition 2024, which made those functions
unsafe because the underlying `setenv(3)` and `unsetenv(3)` are not thread-safe: they may
`realloc(3)` the `environ` pointer array, invalidating pointers held by concurrent threads
calling `getenv(3)`. Both binaries are intentionally single-threaded, making the `unsafe`
blocks sound. Each unsafe block carries a `// SAFETY:` comment explaining the invariant.

### `setjmp`/`longjmp` → `panic`/`catch_unwind` mapping

| C mechanism | Rust analogue | Key difference |
|---|---|---|
| `setjmp(buf)` | `catch_unwind(closure)` | Rust installs a typed landing pad; C saves raw registers |
| `longjmp(buf, val)` | `panic!(...)` | Rust unwind runs `Drop`; C longjmp skips destructors |
| Return value of `setjmp` | `Result<R, Box<dyn Any>>` | Typed in Rust; integer in C |
| `volatile` local | (not needed) | Outer-scope mutations survive `catch_unwind` without annotation |
| Jump to dead frame | (compile error) | Borrow checker prevents saving a reference to a returned frame |

---

## Testing

Unit tests live in `#[cfg(test)]` modules at the bottom of each source file.
Integration tests are in `tests/integration.rs` and exercise each binary as a subprocess.

Run the full test suite:

```bash
cargo nextest run -p proc
```

Run only integration tests:

```bash
cargo nextest run -p proc --test integration
```
