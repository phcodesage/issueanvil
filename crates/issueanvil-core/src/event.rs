//! Typed subsets of GitHub webhook payloads and REST API responses.
//!
//! Only the fields IssueAnvil uses are modeled; unknown fields are ignored
//! because GitHub adds new ones regularly.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// GitHub caps webhook payloads at 25 MB.
pub const MAX_EVENT_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{path} is larger than {MAX_EVENT_BYTES} bytes")]
    TooLarge { path: String },
    #[error("failed to parse {path}: {source}")]
    Parse {
        path: String,
        #[source]
        source: serde_json::Error,
    },
}

/// Reads a JSON file (an event payload or saved API response) into `T`.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T, EventError> {
    let display = path.display().to_string();
    let io_err = |source| EventError::Io {
        path: display.clone(),
        source,
    };
    let len = std::fs::metadata(path).map_err(io_err)?.len();
    if len > MAX_EVENT_BYTES {
        return Err(EventError::TooLarge { path: display });
    }
    let text = std::fs::read_to_string(path).map_err(io_err)?;
    serde_json::from_str(&text).map_err(|source| EventError::Parse {
        path: display,
        source,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repository {
    pub full_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub login: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
}

fn has_label(labels: &[Label], name: &str) -> bool {
    // GitHub label names are unique case-insensitively.
    labels
        .iter()
        .any(|l| l.name.to_lowercase() == name.to_lowercase())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
    /// Present when the REST issues API returns a pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<serde_json::Value>,
}

impl Issue {
    pub fn body_text(&self) -> &str {
        self.body.as_deref().unwrap_or_default()
    }

    pub fn is_pull_request(&self) -> bool {
        self.pull_request.is_some()
    }

    pub fn has_label(&self, name: &str) -> bool {
        has_label(&self.labels, name)
    }
}

/// Payload of the `issues` webhook event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssuesEvent {
    pub action: String,
    pub issue: Issue,
    pub repository: Repository,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitRef {
    #[serde(rename = "ref")]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub user: Option<User>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub additions: Option<u64>,
    #[serde(default)]
    pub deletions: Option<u64>,
    #[serde(default)]
    pub changed_files: Option<u64>,
    #[serde(default)]
    pub commits: Option<u64>,
    #[serde(default)]
    pub base: Option<GitRef>,
    #[serde(default)]
    pub head: Option<GitRef>,
    #[serde(default)]
    pub merged_at: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
}

impl PullRequest {
    pub fn has_label(&self, name: &str) -> bool {
        has_label(&self.labels, name)
    }

    pub fn is_merged(&self) -> bool {
        self.merged_at.is_some()
    }
}

/// Payload of the `pull_request` (or `pull_request_target`) webhook event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PullRequestEvent {
    pub action: String,
    pub pull_request: PullRequest,
    pub repository: Repository,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISSUE_OPENED: &str = include_str!("../../../fixtures/events/issues.opened.json");
    const PR_OPENED: &str = include_str!("../../../fixtures/events/pull_request.opened.json");
    const OPEN_ISSUES: &str = include_str!("../../../fixtures/api/open_issues.json");
    const MERGED_PULLS: &str = include_str!("../../../fixtures/api/merged_pulls.json");

    #[test]
    fn parses_issues_opened_fixture() {
        let event: IssuesEvent = serde_json::from_str(ISSUE_OPENED).unwrap();
        assert_eq!(event.action, "opened");
        assert_eq!(event.issue.number, 42);
        assert_eq!(event.repository.full_name, "octo-org/octo-repo");
        assert!(!event.issue.is_pull_request());
    }

    #[test]
    fn parses_pull_request_opened_fixture() {
        let event: PullRequestEvent = serde_json::from_str(PR_OPENED).unwrap();
        let pr = event.pull_request;
        assert_eq!(pr.number, 7);
        assert_eq!(pr.additions, Some(120));
        assert_eq!(pr.base.as_ref().unwrap().name, "main");
        assert!(pr.has_label("Enhancement"));
        assert!(!pr.is_merged());
    }

    #[test]
    fn parses_api_fixtures() {
        let issues: Vec<Issue> = serde_json::from_str(OPEN_ISSUES).unwrap();
        assert!(issues.iter().any(Issue::is_pull_request));
        let pulls: Vec<PullRequest> = serde_json::from_str(MERGED_PULLS).unwrap();
        assert!(pulls.iter().any(|p| !p.is_merged()));
    }

    #[test]
    fn null_body_is_empty_text() {
        let issue: Issue = serde_json::from_str(r#"{"number":1,"title":"t","body":null}"#).unwrap();
        assert_eq!(issue.body_text(), "");
    }

    #[test]
    fn load_json_reports_path_on_parse_error() {
        let path = std::env::temp_dir().join(format!("issueanvil-bad-{}.json", std::process::id()));
        std::fs::write(&path, "{not json").unwrap();
        let err = load_json::<IssuesEvent>(&path).unwrap_err().to_string();
        std::fs::remove_file(&path).unwrap();
        assert!(err.contains("issueanvil-bad-"), "{err}");
    }
}
