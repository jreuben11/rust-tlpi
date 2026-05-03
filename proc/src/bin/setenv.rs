/// TLPI §6.4 — `putenv` semantics vs `setenv` in Rust.
///
/// Demonstrates setting, overwriting, and removing environment variables.
fn main() {
    // SAFETY: single-threaded; no concurrent env readers.
    unsafe {
        std::env::set_var("DEMO_VAR", "first");
        println!("DEMO_VAR={}", std::env::var("DEMO_VAR").unwrap_or_default());

        std::env::set_var("DEMO_VAR", "overwrite");
        println!(
            "DEMO_VAR={} (after overwrite)",
            std::env::var("DEMO_VAR").unwrap_or_default()
        );

        std::env::remove_var("DEMO_VAR");
        println!(
            "DEMO_VAR={:?} (after remove)",
            std::env::var("DEMO_VAR").ok()
        );
    }
}
