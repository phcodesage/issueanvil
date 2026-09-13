//! The output of every command: a list of intended GitHub side effects.
//!
//! Commands never mutate GitHub directly. They return a [`Plan`], which the
//! CLI prints in dry-run mode or hands to an executor when applying.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Command {
    IssueTriage,
    DuplicateCheck,
    PrSummary,
    ReleaseNotes,
}

/// The issue or pull request a plan acts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub repository: String,
    pub number: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    AddLabels { labels: Vec<String> },
    Comment { body: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub command: Command,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    pub actions: Vec<Action>,
    /// Why the command did nothing, when it did nothing on purpose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<String>,
    /// Generated document (for example release notes Markdown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Human readable explanation of why each decision was made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl Plan {
    pub fn new(command: Command, target: Option<Target>) -> Self {
        Self {
            command,
            target,
            actions: Vec::new(),
            skipped: None,
            output: None,
            notes: Vec::new(),
        }
    }

    pub fn skipped(command: Command, target: Option<Target>, reason: impl Into<String>) -> Self {
        Self {
            skipped: Some(reason.into()),
            ..Self::new(command, target)
        }
    }

    pub fn is_noop(&self) -> bool {
        self.actions.is_empty()
    }
}

/// Hidden marker so a later run can find and update its own comment.
pub fn comment_marker(command: Command) -> String {
    let name = serde_json::to_value(command).expect("command serializes");
    format!("<!-- issueanvil:{} -->", name.as_str().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_actions_with_type_tag() {
        let mut plan = Plan::new(
            Command::IssueTriage,
            Some(Target {
                repository: "o/r".into(),
                number: 1,
            }),
        );
        plan.actions.push(Action::AddLabels {
            labels: vec!["bug".into()],
        });
        let json = serde_json::to_value(&plan).unwrap();
        assert_eq!(json["command"], "issue-triage");
        assert_eq!(json["actions"][0]["type"], "add_labels");
        assert!(json.get("skipped").is_none());
    }

    #[test]
    fn marker_uses_command_name() {
        assert_eq!(
            comment_marker(Command::PrSummary),
            "<!-- issueanvil:pr-summary -->"
        );
    }
}
