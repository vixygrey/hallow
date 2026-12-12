use clap::error::ErrorKind;
use hallow::cli;
use hallow::console::{Console, ProcessConsole};
use hallow::env::Env;
use hallow::fetch::CurlFetcher;
use hallow::files::INTERRUPTED;
use hallow::rite::{self, Failure};
use hallow::runner::ProcessRunner;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = match cli::parse(std::env::args_os()) {
        Ok(args) => args,
        // Help exits 0; usage errors print clap's message and exit 2.
        Err(error) => error.exit(),
    };
    let mut console = ProcessConsole::new();
    let env = Env::from_process();
    // Downloads run curl with the process's own environment.
    let mut fetcher = CurlFetcher::new(env.vars.clone());
    match rite::run(&args, &env, &mut ProcessRunner, &mut fetcher, &mut console) {
        Ok(code) => ExitCode::from(code),
        Err(Failure::Usage(message)) => cli::command()
            .error(ErrorKind::ArgumentConflict, message)
            .exit(),
        Err(Failure::Error(message)) => {
            // If stderr itself is gone there is nowhere left to report to.
            let _ = writeln!(console.err(), "ERROR: {message}");
            ExitCode::from(2)
        }
        Err(Failure::Interrupted) => {
            let _ = writeln!(console.err(), "{INTERRUPTED}");
            ExitCode::from(130)
        }
    }
}
