# shlibs — Shared Libraries (TLPI §41–42)

Rust ports of TLPI chapters 41–42 covering shared library creation, runtime dynamic
loading (`dlopen`/`dlsym`/`dlclose`), and ELF binary introspection.

Topics covered: shared library creation (`crate-type = ["cdylib"]` ≈ `gcc -shared -fPIC`),
runtime loading with `libloading` (wraps `dlopen`/`dlsym`/`dlclose`), ELF structure
(`.dynamic` section, `DT_NEEDED`, `.dynsym`), GNU symbol versioning (`.gnu.version_r`,
`SHT_GNU_VERNEED`), `LD_LIBRARY_PATH`, and RPATH.

TLPI reference: Chapters 41–42 (§41–§42).
C source listings: https://man7.org/tlpi/code/online/all_files_by_chapter.html
TLPI home: https://man7.org/tlpi/

---

## Crate layout

The `shlibs` workspace member contains both the demo binaries and two helper cdylib
sub-crates used by the runtime-loading demos:

```
shlibs/
  Cargo.toml          — bins: prog, dynload, elf_inspect, sym_versions
  src/bin/
    prog.rs           — loads libmod1.so + libmod2.so at runtime
    dynload.rs        — generic dlopen/dlsym wrapper (any lib, any fn(f64)->f64 symbol)
    elf_inspect.rs    — walks .dynamic + .dynsym with the elf crate
    sym_versions.rs   — walks .gnu.version_r (VERNEED) with the elf crate
  tests/
    integration.rs    — end-to-end binary tests against system libm and /bin/ls
  libmod1/            — cdylib exporting x1() — loaded by prog at runtime
  libmod2/            — cdylib exporting x2() — loaded by prog at runtime
```

---

## Key dependencies

| Crate | Version | Purpose |
|---|---|---|
| `libloading` | 0.9 | Safe RAII wrapper over `dlopen`/`dlsym`/`dlclose` |
| `elf` | 0.8 | Zero-copy ELF parser (sections, `.dynamic`, `.dynsym`, symbol versioning) |
| `anyhow` | workspace | Error propagation in `main()` |

Note: `metagoblin` appears in the workspace `Cargo.toml` (version 0.10) but is not used
by the current binaries — the `elf` crate's `SymbolVersionTable` API covers all
GNU symbol-versioning needs without reaching for `metagoblin`.

---

## Binaries

### `prog` — [`src/bin/prog.rs`](src/bin/prog.rs)

**TLPI §42.1** | C source: [`prog.c`](https://man7.org/tlpi/code/online/dist/shlibs/prog.c.html)

Demonstrates the canonical `dlopen` workflow: load two shared libraries at runtime by
path, resolve a symbol from each, call it, then let RAII drop the handles (calling
`dlclose`).  This mirrors the TLPI `prog` example that loads `libfoo.so` / `libbar.so`.

The companion cdylib crates `libmod1` and `libmod2` each export a single
`#[unsafe(no_mangle)] pub extern "C" fn` (`x1` and `x2`), which is the Rust equivalent
of writing a C shared library with `__attribute__((visibility("default")))`.

**Crate usage:**

- `libloading::Library::new(path)` — calls `dlopen(path, RTLD_NOW)` on Linux. `RTLD_NOW`
  resolves all symbols at load time (vs `RTLD_LAZY` which defers until first call); this
  surfaces missing-symbol errors immediately rather than at first call site.
- `lib.get(b"x1\0") -> Symbol<unsafe extern "C" fn()>` — calls `dlsym(handle, "x1")`.
  The return type is parameterised by the caller, providing compile-time type safety that
  the raw C API lacks. `Symbol<T>` borrows the `Library`, preventing use-after-`dlclose`.
- Dropping `lib1` / `lib2` — calls `dlclose(handle)`. The reference count inside `ld.so`
  is decremented; the library is unmapped when the count reaches zero.

**Safety rationale:** `Library::new` and `lib.get` are both `unsafe` because the caller
must guarantee: (1) the library is trusted (no malicious constructors run at `dlopen`
time), and (2) the declared function signature matches the actual exported symbol ABI.

**Usage:**
```
prog <libdir>
prog target/debug
```

---

### `dynload` — [`src/bin/dynload.rs`](src/bin/dynload.rs)

**TLPI §42.1** | C source: [`dynload.c`](https://man7.org/tlpi/code/online/dist/shlibs/dynload.c.html)

Generic `dlopen`/`dlsym` demo: opens any shared library by path, resolves a named
function with signature `fn(f64) -> f64`, calls it with a user-supplied argument, and
prints the result.  Serves as a flexible REPL-style probe for any math library.

Unlike `prog`, which hard-codes two trusted workspace libraries, `dynload` accepts
arbitrary library and symbol names on the command line — illustrating that `dlopen` can
target any ELF shared object accessible via `LD_LIBRARY_PATH` or an absolute path.

**Crate usage:**

- `libloading::Library::new(lib_path)` — `dlopen`. On Linux, `libloading` adds
  `RTLD_NOW | RTLD_LOCAL` by default; `RTLD_LOCAL` prevents the new library's symbols
  from polluting the global symbol namespace.
- `lib.get(func_name.as_bytes()) -> Symbol<unsafe extern "C" fn(f64) -> f64>` — `dlsym`.
  The null terminator is optional when calling `get` with a byte slice; `libloading` appends
  it internally if absent.
- Drop of `lib` — `dlclose`. Because `Symbol` borrows `lib`, the symbol cannot outlive
  the library handle; this is enforced at compile time by the borrow checker.

**Usage:**
```
dynload <lib> <func> <float-arg>
dynload libm.so.6 cos 0.0
dynload libm.so.6 sqrt 2.0
```

---

### `elf_inspect` — [`src/bin/elf_inspect.rs`](src/bin/elf_inspect.rs)

**TLPI §42.7** | C source: analogous to `readelf -d` / `readelf -s`

Parses the `.dynamic` section and `.dynsym` symbol table of an ELF shared library or
executable, printing `DT_NEEDED` dependency entries and the first 20 exported function
and object symbols with their virtual addresses.

This directly mirrors what the runtime linker (`ld.so`) does at program startup: it walks
the `.dynamic` array to find libraries to load (`DT_NEEDED`), the symbol table offsets
(`DT_SYMTAB`, `DT_STRTAB`), and relocation tables (`DT_RELA`/`DT_REL`).  The
`.dynamic` section is a tagged array of `Elf64_Dyn` (`d_tag`, `d_val/d_ptr`) pairs
terminated by `DT_NULL`.

**Crate usage:**

- `ElfBytes::<AnyEndian>::minimal_parse(&data)` — zero-copy parse of the ELF header and
  section/program header tables. `AnyEndian` handles both little-endian (x86-64, ARM)
  and big-endian (SPARC, MIPS) objects without a separate code path. `minimal_parse`
  reads only headers on construction; section data is fetched lazily.
- `elf.find_common_data()` — convenience method that locates `.dynamic`, `.dynsym`, and
  their associated string table (`.dynstr`) in a single pass over section headers,
  returning a `CommonElfData` struct with optional fields for each.
- `common.dynamic` — `DynamicTable` iterator over `Elf64_Dyn` entries. Each entry has
  `d_tag` (e.g. `DT_NEEDED = 1`, `DT_SONAME = 14`, `DT_RPATH = 15`) and `d_val()` /
  `d_ptr()` accessors. `DT_NEEDED` values are offsets into `.dynstr`; resolving them
  yields the dependency `soname` (e.g. `libpthread.so.0`).
- `common.dynsyms` — `SymbolTable` iterator over `Elf64_Sym` entries. `sym.st_symtype()`
  returns the low 4 bits of `st_info` (`STT_FUNC = 2`, `STT_OBJECT = 1`). Symbols with
  `st_value == 0` are undefined (imported); non-zero means the symbol is exported from
  this object.
- `elf::abi::DT_NEEDED`, `STT_FUNC`, `STT_OBJECT` — typed constants from `elf::abi`,
  avoiding raw numeric literals.

**ELF background:**

```
.dynamic (SHT_DYNAMIC):   [DT_NEEDED libc.so.6] [DT_NEEDED libpthread.so.0] ... [DT_NULL]
.dynsym  (SHT_DYNSYM):    Elf64_Sym{ st_name, st_value, st_size, st_info, ... }
.dynstr  (SHT_STRTAB):    null-terminated strings referenced by .dynsym and .dynamic
```

**Usage:**
```
elf_inspect <path-to-.so>
elf_inspect /lib/x86_64-linux-gnu/libm.so.6
elf_inspect /usr/lib/x86_64-linux-gnu/libpthread.so.0
```

---

### `sym_versions` — [`src/bin/sym_versions.rs`](src/bin/sym_versions.rs)

**TLPI §42.7** | C source: analogous to `readelf --version-info`

Walks the `.gnu.version_r` section (`SHT_GNU_VERNEED`) of an ELF object, listing each
dynamic symbol alongside its required version tag and the library that provides it.

GNU symbol versioning (introduced in glibc 2.1) allows a library to export multiple
versions of the same symbol name (e.g. `memcpy@GLIBC_2.2.5` vs `memcpy@GLIBC_2.14`).
An ELF consumer records the exact version it was linked against in `SHT_GNU_VERNEED`.
At load time, `ld.so` checks each required version against the symbol version
definitions (`SHT_GNU_VERDEF`) in the providing library; a mismatch yields a fatal
"version lookup error" before any code runs.

**ELF versioning structures:**

```
.gnu.version     (SHT_GNU_VERSYM):   per-symbol version index (uint16 per .dynsym entry)
.gnu.version_r   (SHT_GNU_VERNEED):  list of { file: soname, requirements: [name, hash, flags] }
.gnu.version_d   (SHT_GNU_VERDEF):   version definitions exported by a library
```

**Crate usage:**

- `elf.symbol_version_table()` — returns `Option<SymbolVersionTable>` containing the
  parsed `SHT_GNU_VERSYM` (per-symbol indices) and `SHT_GNU_VERNEED` (requirements)
  sections. Returns `Ok(None)` for statically linked or unversioned objects.
- `ver_table.get_requirement(idx)` — for symbol index `idx` in `.dynsym`, returns
  `Option<VersionRequirement>` with `name` (e.g. `GLIBC_2.2.5`) and `file` (e.g.
  `libc.so.6`). Returns `None` for locally-defined or unversioned symbols.
- `elf.dynamic_symbol_table()` — returns `(SymbolTable, StringTable)` for `.dynsym` +
  `.dynstr`; used to look up the symbol name alongside the version requirement.
- Imported symbols (`st_value == 0`) are the ones that carry `VERNEED` entries; exported
  symbols carry `VERDEF` entries (not parsed here).

**Usage:**
```
sym_versions <elf-file>
sym_versions /bin/ls
sym_versions /usr/bin/python3
sym_versions /lib/x86_64-linux-gnu/libm.so.6
```

---

## Companion cdylibs

### `libmod1` — `shlibs/libmod1/`
### `libmod2` — `shlibs/libmod2/`

**TLPI §42.1**

Each crate is a `crate-type = ["cdylib"]` Rust library exporting one C-callable
function (`x1` and `x2` respectively) via `#[unsafe(no_mangle)] pub extern "C" fn`.

`cdylib` instructs the Rust toolchain to produce a position-independent shared object
(`.so` on Linux) with a minimal C-compatible ABI — equivalent to compiling a C file
with `gcc -shared -fPIC`.  The `#[unsafe(no_mangle)]` attribute preserves the Rust
symbol name without name-mangling, making it resolvable by `dlsym`.

`extern "C"` specifies the C calling convention: on x86-64 Linux (System V AMD64 ABI)
arguments are passed in `rdi`, `rsi`, `rdx`, ... and the return value in `rax`/`xmm0`.
Without `extern "C"`, Rust uses an unspecified calling convention that changes between
compiler versions.

These crates are the Rust equivalent of the `libfoo.so` / `libbar.so` modules built in
the TLPI C examples.  Cargo places the compiled `.so` files alongside the binary
executables in `target/debug/` or `target/release/`.

---

## Linux linker concepts

### `LD_LIBRARY_PATH` and RPATH

When `dlopen` receives a bare filename (no `/`), `ld.so` searches directories in this
order: (1) `RPATH` embedded in the calling executable, (2) `LD_LIBRARY_PATH` environment
variable, (3) `/etc/ld.so.cache`, (4) `/lib` and `/usr/lib`.  The `prog` binary avoids
this search by constructing an absolute path from the caller-supplied `<libdir>` argument.

### Load-time vs run-time linking

- **Load-time (implicit) linking**: libraries listed in `DT_NEEDED` are loaded by
  `ld.so` before `main()` runs. Symbol resolution failures are fatal at startup.
- **Run-time (explicit) linking**: `dlopen` / `dlsym` as shown in `prog` and `dynload`.
  The library is not listed in `DT_NEEDED`; it is loaded on demand. Missing symbols
  produce errors only when `dlsym` is called, not at program start.

### Reference counting in `ld.so`

`ld.so` maintains a reference count per loaded library. Multiple `dlopen` calls for the
same soname increment the count; each `dlclose` decrements it. The library is unmapped
only when the count reaches zero. `libloading::Library` wraps one `dlopen` call and one
`dlclose` call on drop, making the reference-count semantics explicit in the RAII pattern.

---

## Testing

Unit tests are embedded in each `src/bin/*.rs` file (in `#[cfg(test)] mod tests`).
Integration tests in `tests/integration.rs` exercise the compiled binaries against system
libraries (`/usr/lib/x86_64-linux-gnu/libm.so.6`, `/bin/ls`) and gracefully skip when
the system libraries are not present.

```bash
cargo nextest run -p shlibs              # run all shlibs tests
cargo nextest run -p shlibs -E 'test(dynload)'   # run only dynload tests
```
