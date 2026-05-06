# getopt — Option Parsing (TLPI §4.2)

Intro: POSIX option parsing with short options (`-n`, `-s`, `-p`) carrying optional or
required arguments, boolean flags, positional remainder collection, and `--` termination.
The C originals use `getopt(3)` / `getopt_long(3)` with the global cursor `optind` and the
global pointers `optarg` / `optopt`. This Rust port replaces that global-state machinery
with `clap`'s compile-time derive API, which generates a type-safe `Args` struct, validates
argument types automatically, and emits `--help` / `--version` output without extra code.

TLPI reference: Chapter 4 (§4.2). C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `t_getopt` — [`src/bin/t_getopt.rs`](src/bin/t_getopt.rs)

**TLPI §4.2** | C source: [`t_getopt.c`](https://man7.org/tlpi/code/online/dist/getopt/t_getopt.c.html)

Demonstrates POSIX short-option and GNU long-option parsing. In the C version `getopt`
advances the global `optind` index on each call and writes the current option's argument
into `optarg`; errors leave the unrecognised character in `optopt`. The loop terminates
when `getopt` returns `-1`, after which `argv[optind..]` contains the remaining positional
arguments.

The Rust port abandons the global-variable model entirely. `clap`'s `#[derive(Parser)]`
macro inspects field annotations at compile time and synthesises a parser that reads
`std::env::args()` instead of the raw C `argv` pointer array. Type coercions (`-n NUM`
parsed directly to `i64`) happen inside `clap` before `main` is entered, so the
application code never sees a raw string for a numeric option. Unknown flags produce a
structured error returned from `Args::try_parse_from`, which prints a usage message and
exits — matching the `opterr`/`optopt` error-reporting behaviour of `getopt(3)` without any
unsafe code.

The `--` argument terminator (everything after it treated as positional) is handled
automatically by `clap` and collected into the `rest: Vec<String>` field, equivalent to
`argv[optind..]` after `getopt` returns `-1`.

**Crate usage:**

- `clap` (derive feature) — replaces `getopt(3)` / `getopt_long(3)`; the `#[derive(Parser)]`
  macro on `Args` generates the full option parser at compile time, including type
  validation, `--help`, and usage-error messages. `Args::parse()` reads `std::env::args()`
  internally; `Args::try_parse_from(iter)` is the testable variant used in unit tests.
- `std::env::args()` — the Rust equivalent of `(argc, argv)`; yields owned `String` values
  rather than raw `*const c_char` pointers, so no `CStr` conversion is needed and
  non-UTF-8 arguments produce a panic rather than silent misinterpretation.

**C vs Rust comparison:**

| C (`getopt`) | Rust (`clap` derive) |
|---|---|
| Global `optind`, `optarg`, `optopt` | Per-invocation typed `Args` struct |
| `while ((opt = getopt(...)) != -1)` loop | `Args::parse()` — no loop in application code |
| `argv[optind..]` for positional args | `args.rest: Vec<String>` |
| Runtime string-to-int conversion | Compile-time field type `Option<i64>` |
| `opterr` toggle for error messages | `clap` always prints; `try_parse_from` returns `Err` |
| POSIX stops at first non-option (`+` prefix) | `clap` default is GNU-style (intermixed); POSIX ordering available via `Command::allow_hyphen_values` |
