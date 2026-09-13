//! End-to-end tests driving the `issueanvil` binary with fixture files.

use std::path::{Path, PathBuf};
use std::process::Command;

use assert_cmd::prelude::*;
use predicates::prelude::*;
use serde_json::Value;

const FAKE_GITHUB_TOKEN: &str = "ghp_FAKEtoken0123456789abcdefghijklmn";
const FAKE_OPENAI_KEY: &str = "not-a-real-key-but-still-secret-42";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(path: &str) -> PathBuf {
    root().join("fixtures").join(path)
}

fn example_config() -> PathBuf {
    root().join("examples/issueanvil.yml")
}

/// The binary, isolated from the caller's environment and working directory.
fn issueanvil(cwd: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_issueanvil"));
    cmd.current_dir(cwd);
    for var in [
        "GITHUB_EVENT_PATH",
        "ISSUEANVIL_CONFIG",
        "ISSUEANVIL_APPLY",
        "ISSUEANVIL_LOG_FORMAT",
        "GITHUB_TOKEN",
        "OPENAI_API_KEY",
    ] {
        cmd.env_remove(var);
    }
    cmd
}

fn with_example_config(cwd: &Path) -> Command {
    let mut cmd = issueanvil(cwd);
    cmd.arg("--config").arg(example_config());
    cmd
}

fn run_json(cmd: &mut Command) -> Value {
    let output = cmd.assert().success().get_output().stdout.clone();
    serde_json::from_slice(&output).expect("stdout is a JSON plan")
}

#[test]
fn issue_triage_labels_fixture_issue() {
    let dir = tempfile::tempdir().unwrap();
    let plan = run_json(
        with_example_config(dir.path())
            .args(["issue-triage", "--event"])
            .arg(fixture("events/issues.opened.json")),
    );
    assert_eq!(plan["dry_run"], true);
    assert_eq!(plan["command"], "issue-triage");
    assert_eq!(plan["target"]["repository"], "octo-org/octo-repo");
    assert_eq!(plan["target"]["number"], 42);
    assert_eq!(
        plan["actions"],
        serde_json::json!([{ "type": "add_labels", "labels": ["bug"] }])
    );
}

#[test]
fn issue_triage_reads_event_path_from_environment() {
    let dir = tempfile::tempdir().unwrap();
    let plan = run_json(
        with_example_config(dir.path())
            .env("GITHUB_EVENT_PATH", fixture("events/issues.edited.json"))
            .arg("issue-triage"),
    );
    assert_eq!(plan["target"]["number"], 43);
    assert_eq!(plan["actions"], serde_json::json!([]));
    assert!(
        plan["notes"][0]
            .as_str()
            .unwrap()
            .contains("already present")
    );
}

#[test]
fn duplicate_check_reports_similar_issue() {
    let dir = tempfile::tempdir().unwrap();
    let plan = run_json(
        with_example_config(dir.path())
            .args(["duplicate-check", "--event"])
            .arg(fixture("events/issues.opened.json"))
            .arg("--candidates")
            .arg(fixture("api/open_issues.json")),
    );
    let actions = plan["actions"].as_array().unwrap();
    assert_eq!(
        actions[0]["labels"],
        serde_json::json!(["possible-duplicate"])
    );
    let body = actions[1]["body"].as_str().unwrap();
    assert!(body.contains("#17"));
    assert!(!body.contains("#30") && !body.contains("#42 "));
}

#[test]
fn pr_summary_comments_on_fixture_pull_request() {
    let dir = tempfile::tempdir().unwrap();
    let plan = run_json(
        with_example_config(dir.path())
            .args(["pr-summary", "--event"])
            .arg(fixture("events/pull_request.opened.json")),
    );
    assert_eq!(plan["target"]["number"], 7);
    let body = plan["actions"][0]["body"].as_str().unwrap();
    assert!(body.contains("### Pull request summary"));
    assert!(body.contains("| Closes | #17 |"));
}

#[test]
fn release_notes_renders_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let plan = run_json(
        with_example_config(dir.path())
            .args(["release-notes", "--title", "v0.2.0", "--pulls"])
            .arg(fixture("api/merged_pulls.json")),
    );
    let notes = plan["output"].as_str().unwrap();
    assert!(notes.starts_with("## v0.2.0\n"));
    assert!(notes.contains("### Features"));
    assert!(!notes.contains("Bump CI cache action"));
    assert!(plan.get("target").is_none());
}

#[test]
fn output_flag_writes_file_instead_of_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("plan.json");
    with_example_config(dir.path())
        .args(["pr-summary", "--event"])
        .arg(fixture("events/pull_request.opened.json"))
        .arg("--output")
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap();
    assert_eq!(plan["command"], "pr-summary");
}

#[test]
fn missing_config_file_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let assert = issueanvil(dir.path())
        .args(["issue-triage", "--event"])
        .arg(fixture("events/issues.opened.json"))
        .assert()
        .success()
        .stderr(predicate::str::contains("using built-in defaults"));
    let plan: Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    assert_eq!(plan["actions"], serde_json::json!([]));
}

#[test]
fn default_config_path_is_used_when_present() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".github")).unwrap();
    std::fs::copy(example_config(), dir.path().join(".github/issueanvil.yml")).unwrap();
    issueanvil(dir.path())
        .arg("validate-config")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "config is valid (.github/issueanvil.yml)",
        ));
}

#[test]
fn invalid_config_fails_with_message() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("bad.yml");
    std::fs::write(&config, "version: 1\nai:\n  api_key: sk-abc\n").unwrap();
    issueanvil(dir.path())
        .arg("--config")
        .arg(&config)
        .arg("validate-config")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown field `api_key`"));
}

#[test]
fn wrong_event_type_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    with_example_config(dir.path())
        .args(["issue-triage", "--event"])
        .arg(fixture("events/pull_request.opened.json"))
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing field `issue`"));
}

#[test]
fn missing_event_argument_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    issueanvil(dir.path())
        .arg("issue-triage")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--event"));
}

#[test]
fn apply_is_refused_until_implemented() {
    let dir = tempfile::tempdir().unwrap();
    with_example_config(dir.path())
        .args(["--apply", "issue-triage", "--event"])
        .arg(fixture("events/issues.opened.json"))
        .assert()
        .failure()
        .stderr(predicate::str::contains("--apply is not implemented yet"));
}

#[test]
fn schema_command_matches_committed_schema() {
    let dir = tempfile::tempdir().unwrap();
    let committed = std::fs::read_to_string(root().join("schema/issueanvil.schema.json"))
        .unwrap()
        .replace("\r\n", "\n");
    issueanvil(dir.path())
        .arg("schema")
        .assert()
        .success()
        .stdout(committed);
}

#[test]
fn secrets_never_appear_in_output_or_logs() {
    let dir = tempfile::tempdir().unwrap();
    let event: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture("events/pull_request.opened.json")).unwrap(),
    )
    .unwrap();
    let mut event = event;
    event["pull_request"]["title"] = format!("leak {FAKE_GITHUB_TOKEN} {FAKE_OPENAI_KEY}").into();
    event["pull_request"]["user"]["login"] = FAKE_OPENAI_KEY.into();
    let event_path = dir.path().join("event.json");
    std::fs::write(&event_path, event.to_string()).unwrap();

    let output = with_example_config(dir.path())
        .env("GITHUB_TOKEN", FAKE_GITHUB_TOKEN)
        .env("OPENAI_API_KEY", FAKE_OPENAI_KEY)
        .args(["-vv", "--log-format", "json", "pr-summary", "--event"])
        .arg(&event_path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for secret in [FAKE_GITHUB_TOKEN, FAKE_OPENAI_KEY] {
        assert!(!stdout.contains(secret), "secret leaked to stdout");
        assert!(!stderr.contains(secret), "secret leaked to stderr");
    }
    assert!(stdout.contains("[REDACTED]"));
    for line in stderr.lines() {
        serde_json::from_str::<Value>(line).expect("every log line is JSON");
    }
}
