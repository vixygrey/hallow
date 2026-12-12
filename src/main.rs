use clap::error::ErrorKind;
use hallow::cli;
use hallow::rite::{self, Failure};
use std::io::IsTerminal;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args_os()) {
        Ok(args) => args,
        // Help exits 0; usage errors print clap's message and exit 2.
        Err(error) => error.exit(),
    };
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mut stdout = std::io::stdout().lock();
    match rite::run(&args, terminal, &mut stdout) {
        Ok(code) => ExitCode::from(code),
        Err(Failure::Usage(message)) => cli::command()
            .error(ErrorKind::ArgumentConflict, message)
            .exit(),
        Err(Failure::Error(message)) => {
            eprintln!("ERROR: {message}");
            ExitCode::from(2)
        }
    }
}
