//! TLPI §4.2 — command-line option parsing with `clap`, replacing `getopt(3)`/`getopt_long(3)`.
//!
//! In C, `getopt` and `getopt_long` parse `argc`/`argv` in-place, maintaining a global
//! `optind` cursor and writing to global `optarg`/`optopt`. This Rust port uses `clap`'s
//! derive API instead, which generates a type-safe `Args` struct at compile time and
//! handles `--help`/`--version` automatically, eliminating the global-state footguns.
//!
//! Key concept: `clap` models POSIX option conventions (short `-n`, long `--num`, optional
//! and required arguments, positional remainder) without any unsafe code.
//!
//! Usage: `t_getopt [-n NUM] [-s STR] [-p] [arg...]`
use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "t_getopt",
    about = "Demonstrate short and long option parsing (clap replaces getopt)"
)]
struct Args {
    /// Integer parameter (short -n, long --num)
    #[arg(short, long, value_name = "NUM")]
    num: Option<i64>,

    /// String parameter (short -s, long --str)
    #[arg(short, long = "str", value_name = "STR")]
    string: Option<String>,

    /// Boolean flag (short -p, long --print)
    #[arg(short, long)]
    print: bool,

    /// Remaining positional arguments
    rest: Vec<String>,
}

fn main() {
    // `Args::parse()` reads `std::env::args()`, validates types, and exits with a usage
    // message on error — equivalent to the error-handling boilerplate around `getopt` in C.
    let args = Args::parse();

    if let Some(n) = args.num {
        println!("-n or --num: {n}");
    }
    if let Some(s) = &args.string {
        println!("-s or --str: {s}");
    }
    if args.print {
        println!("-p or --print: true");
    }
    // Positional arguments follow the last option; equivalent to `argv[optind..]` in C.
    for (i, arg) in args.rest.iter().enumerate() {
        println!("argv[{i}]: {arg}");
    }
}
