//! TLPI §42.7 — Inspect ELF `.dynamic` section and dynamic symbols of a shared library.
//!
//! ELF shared libraries carry a `.dynamic` section that the runtime linker
//! (`ld.so`) reads to find dependencies (`DT_NEEDED`), the symbol table
//! (`DT_SYMTAB`/`DT_STRTAB`), and relocation tables.  This binary parses
//! these structures directly using the `elf` crate, reproducing what tools
//! like `readelf -d` and `readelf -s` show.
//!
//! Demonstrates: `ElfBytes::find_common_data`, `DynamicTable` iteration,
//! `DT_NEEDED` tag filtering, and `.dynsym` symbol type inspection.
//!
//! Usage: `elf_inspect <path-to-.so>`
//! Example: `elf_inspect /lib/x86_64-linux-gnu/libm.so.6`
use anyhow::{Context, Result, bail};
use elf::ElfBytes;
use elf::abi::{DT_NEEDED, STT_FUNC, STT_OBJECT};
use elf::endian::AnyEndian;
use elf::string_table::StringTable;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <elf-file>", args[0]);
    }
    let path = &args[1];
    let data = std::fs::read(path).with_context(|| format!("read {path}"))?;
    let elf =
        ElfBytes::<AnyEndian>::minimal_parse(&data).with_context(|| format!("parse ELF {path}"))?;

    println!("=== ELF file: {path} ===");
    println!(
        "Class: {:?}  Type: {}  Arch: {}",
        elf.ehdr.class, elf.ehdr.e_type, elf.ehdr.e_machine,
    );

    // find_common_data locates .dynamic, .dynsym, and their string tables in one pass.
    let common = elf.find_common_data().context("find_common_data")?;

    // The dynamic string table (.dynstr) serves both DT_NEEDED entries and .dynsym names.
    let empty_strtab = StringTable::new(b"");
    let dyn_strtab = common.dynsyms_strs.as_ref().unwrap_or(&empty_strtab);

    // Walk .dynamic for DT_NEEDED entries (shared library dependencies).
    println!("\n--- .dynamic DT_NEEDED ---");
    if let Some(dynamic) = common.dynamic {
        let needed: Vec<&str> = dynamic
            .into_iter()
            .filter(|e| e.d_tag == DT_NEEDED)
            .filter_map(|e| {
                let off = usize::try_from(e.d_val()).ok()?;
                dyn_strtab.get(off).ok()
            })
            .collect();
        if needed.is_empty() {
            println!("  (none)");
        } else {
            for name in needed {
                println!("  NEEDED  {name}");
            }
        }
    } else {
        println!("  (no .dynamic section)");
    }

    // List exported dynamic symbols (functions and objects only).
    println!("\n--- .dynsym (functions + objects, first 20) ---");
    if let Some(dynsyms) = common.dynsyms {
        let sym_strtab = common.dynsyms_strs.as_ref().unwrap_or(&empty_strtab);
        let mut printed = 0usize;
        for sym in dynsyms {
            let stype = sym.st_symtype();
            if (stype != STT_FUNC && stype != STT_OBJECT) || sym.st_value == 0 {
                continue;
            }
            let name = sym_strtab.get(sym.st_name as usize).unwrap_or("?");
            let kind = if stype == STT_FUNC { "FUNC" } else { "OBJ " };
            println!("  {kind}  {:016x}  {name}", sym.st_value);
            printed += 1;
            if printed >= 20 {
                println!("  ... (truncated at 20 symbols)");
                break;
            }
        }
        if printed == 0 {
            println!("  (no FUNC/OBJECT symbols with non-zero address)");
        }
    } else {
        println!("  (no .dynsym section)");
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use elf::ElfBytes;
    use elf::abi::DT_NEEDED;
    use elf::endian::AnyEndian;

    fn libm_path() -> Option<String> {
        for p in &[
            "/lib/x86_64-linux-gnu/libm.so.6",
            "/usr/lib/x86_64-linux-gnu/libm.so.6",
            "/lib64/libm.so.6",
        ] {
            if std::path::Path::new(p).exists() {
                return Some((*p).to_string());
            }
        }
        None
    }

    #[test]
    fn test_elf_parse_libm_dynamic() {
        let Some(path) = libm_path() else {
            eprintln!("libm not found, skipping");
            return;
        };
        let data = std::fs::read(&path).expect("read libm");
        let elf = ElfBytes::<AnyEndian>::minimal_parse(&data).expect("parse");
        let common = elf.find_common_data().expect("find_common_data");
        assert!(
            common.dynamic.is_some(),
            "libm should have a .dynamic section"
        );
    }

    #[test]
    fn test_elf_libm_has_needed_entries() {
        let Some(path) = libm_path() else {
            eprintln!("libm not found, skipping");
            return;
        };
        let data = std::fs::read(&path).expect("read libm");
        let elf = ElfBytes::<AnyEndian>::minimal_parse(&data).expect("parse");
        let common = elf.find_common_data().expect("find_common_data");
        let dynamic = common.dynamic.expect("dynamic table");
        let strtab = common.dynsyms_strs.expect("dynstr");
        let has_needed = dynamic
            .into_iter()
            .filter(|e| e.d_tag == DT_NEEDED)
            .any(|e| usize::try_from(e.d_val()).is_ok_and(|off| strtab.get(off).is_ok()));
        assert!(
            has_needed,
            "libm should NEED at least one library, got none"
        );
    }
}
