# memalloc — Memory Allocation (TLPI §7)

This crate demonstrates heap management through the Linux program break interface. The *program break* is the virtual address immediately past the end of the BSS segment; raising it via `brk(2)`/`sbrk(2)` expands the heap, and lowering it returns pages to the kernel.

`malloc(3)` (glibc ptmalloc) manages a free list of heap blocks on top of `brk`/`sbrk`. For small allocations it expands the program break when the free list is exhausted. For large allocations (above `M_MMAP_THRESHOLD`, default 128 KiB) it uses `mmap(2)` instead, bypassing the program break entirely. `free(3)` returns a block to the free list; it lowers the program break only when the contiguous free block at the top of the heap exceeds `M_TRIM_THRESHOLD` (default 128 KiB). Freeing blocks in the interior of the heap causes *external fragmentation* — the program break stays high even though memory is nominally available.

Rust's global allocator (`mimalloc` or the system allocator) follows the same underlying `brk`/`mmap` strategy. `Vec` growth calls `realloc`, which may call `brk` for expansion or `mmap` for large buffers.

Neither `rustix` nor `nix` exposes `brk(2)`/`sbrk(2)` — these are deliberately omitted from safe Rust wrappers because directly manipulating the program break while `malloc` is also active is unsafe. This crate therefore uses `libc` as the escape hatch, matching the CLAUDE.md "libc escape hatch" policy for syscalls not wrapped by rustix/nix.

TLPI reference: Chapter 7 (§7). C source: https://man7.org/tlpi/code/online/all_files_by_chapter.html

---

## Binaries

### `free_and_sbrk` — [`src/bin/free_and_sbrk.rs`](src/bin/free_and_sbrk.rs)

**TLPI §7.1** | C source: [`free_and_sbrk.c`](https://man7.org/tlpi/code/online/dist/memalloc/free_and_sbrk.c.html)

Allocates a configurable number of fixed-size heap blocks via `malloc`, then frees a configurable strided subset of them, printing the program break before allocation, after allocation, and after the selective frees. This makes the M_TRIM_THRESHOLD behaviour observable: freeing interior blocks does not lower the break; only freeing the topmost block (when the resulting free region is large enough) causes glibc to call `brk` to shrink the heap. The heap delta after allocation typically exceeds `num_allocs * block_size` because each `malloc` block carries an 8- or 16-byte metadata header and glibc may over-allocate to fill its internal arena slabs or align to page boundaries.

**Crate usage:**

- `libc::sbrk(0)` — reads the current program break without changing it (passing delta 0 is the conventional way to observe the break); used before allocation, after allocation, and after frees to show heap movement.
- `libc::malloc(block_size)` — allocates a raw heap block; calls `brk`/`sbrk` internally when the free list is exhausted, otherwise carves from an existing free chunk.
- `libc::free(ptr)` — returns a block to ptmalloc's free list; coalesces adjacent free chunks when possible; may call `brk` to contract the heap if the top-of-heap free block exceeds `M_TRIM_THRESHOLD` (128 KiB default).

**Usage:**

```
free_and_sbrk [num-allocs [block-size [free-step [start-free [end-free]]]]]
```

Defaults: 10 allocations of 4096 bytes each; free every block (step 1) from index 0 to num-allocs.

Example — allocate 100 × 1 KiB blocks, then free every other block starting at index 2:

```
free_and_sbrk 100 1024 2 2 100
```
