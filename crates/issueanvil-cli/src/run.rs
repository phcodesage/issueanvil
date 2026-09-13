use std::io::Write as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use issueanvil_core::config::{Config, DEFAULT_CONFIG_PATH, json_schema};
use issueanvil_core::event::{Issue, IssuesEvent, PullRequest, PullRequestEvent, load_json};
use issueanvil_core::plan::Plan;
use issueanvil_core::redact::redact_values;
use issueanvil_core::rules;
use serde::Serialize;

use crate::args::{Cli, Commands};
use crate::logging::secret_values;

/// What the CLI prints: the plan plus whether it was only a dry run.
#[derive(Serialize)]
struct Report<'a> {
    dry_run: bool,
    #[serde(flatten)]
    plan: &'a Plan,
}

pub fn run(cli: &Cli) -> Result<()> {
    match &cli.command {
        Commands::Schema => write_output(cli.output.as_deref(), &json_schema()),
        Commands::ValidateConfig => {
            let (_, source) = load_config(cli.config.as_deref())?;
            write_output(
                cli.output.as_deref(),
                &format!("config is valid ({source})\n"),
            )
        }
        Commands::IssueTriage(args) => {
            let (config, _) = load_config(cli.config.as_deref())?;
            let event: IssuesEvent = load_json(&args.event)?;
            emit_plan(cli, &rules::issue_triage(&config.issue_triage, &event))
        }
        Commands::DuplicateCheck(args) => {
            let (config, _) = load_config(cli.config.as_deref())?;
            let event: IssuesEvent = load_json(&args.event.event)?;
            let candidates: Vec<Issue> = load_json(&args.candidates)?;
            emit_plan(
                cli,
                &rules::duplicate_check(&config.duplicate_check, &event, &candidates),
            )
        }
        Commands::PrSummary(args) => {
            let (config, _) = load_config(cli.config.as_deref())?;
            let event: PullRequestEvent = load_json(&args.event)?;
            emit_plan(cli, &rules::pr_summary(&config.pr_summary, &event))
        }
        Commands::ReleaseNotes(args) => {
            let (config, _) = load_config(cli.config.as_deref())?;
            let pulls: Vec<PullRequest> = load_json(&args.pulls)?;
            emit_plan(
                cli,
                &rules::release_notes(&config.release_notes, &args.title, &pulls),
            )
        }
    }
}

/// Loads the explicit config, else the default path if present, else defaults.
fn load_config(explicit: Option<&Path>) -> Result<(Config, String)> {
    let path = match explicit {
        Some(path) => path,
        None if Path::new(DEFAULT_CONFIG_PATH).exists() => Path::new(DEFAULT_CONFIG_PATH),
        None => {
            tracing::warn!(
                path = DEFAULT_CONFIG_PATH,
                "no config file found; using built-in defaults"
            );
            return Ok((Config::default(), "built-in defaults".to_owned()));
        }
    };
    let source = path.display().to_string();
    let config = Config::load(path).with_context(|| format!("loading config {source}"))?;
    tracing::debug!(path = %source, "config loaded");
    Ok((config, source))
}

fn emit_plan(cli: &Cli, plan: &Plan) -> Result<()> {
    let target = plan
        .target
        .as_ref()
        .map(|t| format!("{}#{}", t.repository, t.number));
    tracing::info!(
        command = ?plan.command,
        target = target.as_deref().unwrap_or("-"),
        actions = plan.actions.len(),
        skipped = plan.skipped.is_some(),
        dry_run = !cli.apply,
        "plan ready"
    );
    for note in &plan.notes {
        tracing::debug!(note = %note, "decision");
    }
    if cli.apply && !plan.is_noop() {
        bail!("--apply is not implemented yet; rerun without it to print the plan");
    }

    let report = Report {
        dry_run: !cli.apply,
        plan,
    };
    let mut json = serde_json::to_string_pretty(&report)?;
    json.push('\n');
    write_output(
        cli.output.as_deref(),
        &redact_values(&json, &secret_values()),
    )
}

fn write_output(path: Option<&Path>, text: &str) -> Result<()> {
    match path {
        Some(path) => std::fs::write(path, text)
            .with_context(|| format!("failed to write {}", path.display())),
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(text.as_bytes())?;
            stdout.flush()?;
            Ok(())
        }
    }
}
