//! Deterministic rules engine behind each command.
//!
//! Every function here is pure: the same config and input always produce the
//! same [`Plan`](crate::plan::Plan). Nothing here performs I/O.

pub mod duplicate;
pub mod pr_summary;
pub mod release_notes;
pub mod text;
pub mod triage;

pub use duplicate::duplicate_check;
pub use pr_summary::pr_summary;
pub use release_notes::release_notes;
pub use triage::issue_triage;

#[cfg(test)]
pub(crate) mod test_support {
    use crate::event::{Issue, IssuesEvent, Label, Repository};

    pub fn issue(number: u64, title: &str, body: &str, labels: &[&str]) -> Issue {
        Issue {
            number,
            title: title.to_owned(),
            body: Some(body.to_owned()),
            labels: labels
                .iter()
                .map(|name| Label {
                    name: (*name).to_owned(),
                })
                .collect(),
            state: Some("open".to_owned()),
            html_url: None,
            pull_request: None,
        }
    }

    pub fn issues_event(action: &str, issue: Issue) -> IssuesEvent {
        IssuesEvent {
            action: action.to_owned(),
            issue,
            repository: Repository {
                full_name: "octo-org/octo-repo".to_owned(),
            },
        }
    }
}
