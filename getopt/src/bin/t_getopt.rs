/// TLPI §4.2 — clap replacement for `getopt(3)`/`getopt_long(3)`.
///
/// Demonstrates short and long option parsing that mirrors the C `t_getopt.c` example.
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
    for (i, arg) in args.rest.iter().enumerate() {
        println!("argv[{i}]: {arg}");
    }
}
