use std::path::PathBuf;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

/// Automate issue triage, duplicate detection, PR summaries and release notes.
///
/// Every command prints a JSON plan of the changes it would make. Nothing is
/// written to GitHub unless --apply is given.
#[derive(Debug, Parser)]
#[command(name = "issueanvil", version = issueanvil_core::VERSION)]
pub struct Cli {
    /// YAML config file. Defaults to .github/issueanvil.yml when it exists.
    #[arg(long, global = true, env = "ISSUEANVIL_CONFIG")]
    pub config: Option<PathBuf>,

    /// Apply the plan to GitHub instead of only printing it.
    #[arg(long, global = true, env = "ISSUEANVIL_APPLY")]
    pub apply: bool,

    /// Write the plan JSON to this file instead of stdout.
    #[arg(long, global = true)]
    pub output: Option<PathBuf>,

    /// Log format for stderr.
    #[arg(
        long,
        global = true,
        value_enum,
        default_value_t = LogFormat::Text,
        env = "ISSUEANVIL_LOG_FORMAT"
    )]
    pub log_format: LogFormat,

    /// Increase log verbosity (-v debug, -vv trace).
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    Text,
    Json,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Label an issue using the configured keyword and pattern rules.
    IssueTriage(EventArgs),
    /// Find existing issues similar to a newly opened one.
    DuplicateCheck(DuplicateCheckArgs),
    /// Summarize a pull request as a comment.
    PrSummary(EventArgs),
    /// Draft release notes from merged pull requests.
    ReleaseNotes(ReleaseNotesArgs),
    /// Validate the config file and exit.
    ValidateConfig,
    /// Print the JSON Schema for the config file.
    Schema,
}

#[derive(Debug, Args)]
pub struct EventArgs {
    /// GitHub event payload JSON (set automatically inside GitHub Actions).
    #[arg(long, env = "GITHUB_EVENT_PATH")]
    pub event: PathBuf,
}

#[derive(Debug, Args)]
pub struct DuplicateCheckArgs {
    #[command(flatten)]
    pub event: EventArgs,

    /// JSON array of existing issues, in GitHub REST "list issues" format.
    #[arg(long)]
    pub candidates: PathBuf,
}

#[derive(Debug, Args)]
pub struct ReleaseNotesArgs {
    /// JSON array of pull requests, in GitHub REST "list pull requests" format.
    #[arg(long)]
    pub pulls: PathBuf,

    /// Release heading, usually the tag name.
    #[arg(long)]
    pub title: String,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_consistent() {
        super::Cli::command().debug_assert();
    }
}
