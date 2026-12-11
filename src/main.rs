use std::process::ExitCode;

const USAGE: &str = "\
Hallow (Rust port, in progress)

This binary is not the rite yet. Run ./setup.sh, which still uses the Python version.

Usage: hallow --help
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("ERROR: the Rust rite is not ready yet; run ./setup.sh");
            ExitCode::from(2)
        }
    }
}
