use clap::error::ErrorKind;
use hallow::cli;
use std::io::IsTerminal;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args_os()) {
        Ok(args) => args,
        // Help exits 0; usage errors print clap's message and exit 2.
        Err(error) => error.exit(),
    };
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if let Err(message) = args.check(terminal).and_then(|()| args.check_selection()) {
        cli::command()
            .error(ErrorKind::ArgumentConflict, message)
            .exit();
    }
    eprintln!("ERROR: the Rust rite is not ready yet; run ./setup.sh");
    ExitCode::from(2)
}
