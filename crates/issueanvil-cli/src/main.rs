use clap::Parser;

/// Automate issue triage, duplicate detection, PR summaries and release notes.
#[derive(Debug, Parser)]
#[command(name = "issueanvil", version = issueanvil_core::VERSION)]
struct Cli {}

fn main() -> anyhow::Result<()> {
    let _cli = Cli::parse();
    Ok(())
}
