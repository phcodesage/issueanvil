//! `issueanvil` command-line interface.

mod args;
mod logging;
mod run;

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = args::Cli::parse();
    logging::init(cli.log_format, cli.verbose);
    match run::run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let message = issueanvil_core::redact::redact_values(
                &format!("{err:#}"),
                &logging::secret_values(),
            );
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
