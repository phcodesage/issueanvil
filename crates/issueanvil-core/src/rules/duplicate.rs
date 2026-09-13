//! `duplicate-check`: flag newly opened issues similar to existing ones.
//!
//! Similarity is a weighted Jaccard score over distinctive words, so results
//! are deterministic and explainable. No embeddings, no external services.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::text::{jaccard, sanitize_inline, significant_words};
use crate::config::DuplicateCheckConfig;
use crate::event::{Issue, IssuesEvent};
use crate::plan::{Action, Command, Plan, Target, comment_marker};

/// Share of the score that comes from titles alone; the rest compares
/// title and body together.
const TITLE_WEIGHT: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateCandidate {
    pub number: u64,
    pub title: String,
    pub score: f64,
}

/// Similarity of two issues in [0, 1], rounded to three decimals.
pub fn similarity(a: &Issue, b: &Issue) -> f64 {
    let title = jaccard(&significant_words(&a.title), &significant_words(&b.title));
    let full = jaccard(&all_words(a), &all_words(b));
    let score = TITLE_WEIGHT * title + (1.0 - TITLE_WEIGHT) * full;
    (score * 1000.0).round() / 1000.0
}

fn all_words(issue: &Issue) -> BTreeSet<String> {
    let mut words = significant_words(&issue.title);
    words.extend(significant_words(issue.body_text()));
    words
}

/// Best matches for `issue` among `candidates`, highest score first.
/// The issue itself and pull requests are never reported.
pub fn find_duplicates(
    issue: &Issue,
    candidates: &[Issue],
    threshold: f64,
    max_results: usize,
) -> Vec<DuplicateCandidate> {
    let mut found: Vec<DuplicateCandidate> = candidates
        .iter()
        .filter(|c| c.number != issue.number && !c.is_pull_request())
        .map(|c| DuplicateCandidate {
            number: c.number,
            title: c.title.clone(),
            score: similarity(issue, c),
        })
        .filter(|c| c.score >= threshold)
        .collect();
    found.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.number.cmp(&b.number)));
    found.truncate(max_results);
    found
}

pub fn duplicate_check(
    config: &DuplicateCheckConfig,
    event: &IssuesEvent,
    candidates: &[Issue],
) -> Plan {
    let command = Command::DuplicateCheck;
    let issue = &event.issue;
    let target = Some(Target {
        repository: event.repository.full_name.clone(),
        number: issue.number,
    });
    if !config.enabled {
        return Plan::skipped(command, target, "duplicate_check is disabled in config");
    }
    if event.action != "opened" {
        return Plan::skipped(
            command,
            target,
            format!(
                "issues.{} events are not checked for duplicates",
                event.action
            ),
        );
    }
    if issue.is_pull_request() {
        return Plan::skipped(command, target, "target is a pull request");
    }

    let mut plan = Plan::new(command, target);
    let found = find_duplicates(issue, candidates, config.threshold, config.max_results);
    plan.notes.push(format!(
        "compared against {} issues; {} at or above threshold {}",
        candidates.len(),
        found.len(),
        config.threshold
    ));
    if found.is_empty() {
        return plan;
    }
    if let Some(label) = config.label.as_ref().filter(|l| !issue.has_label(l)) {
        plan.actions.push(Action::AddLabels {
            labels: vec![label.clone()],
        });
    }
    plan.actions.push(Action::Comment {
        body: render_comment(&found),
    });
    plan
}

fn render_comment(found: &[DuplicateCandidate]) -> String {
    let mut body = comment_marker(Command::DuplicateCheck);
    body.push_str("\nThis issue may be a duplicate of:\n\n");
    for candidate in found {
        let _ = writeln!(
            body,
            "- #{} {} (similarity {:.2})",
            candidate.number,
            sanitize_inline(&candidate.title),
            candidate.score
        );
    }
    body.push_str(
        "\n_Found by IssueAnvil's deterministic similarity check. \
         A maintainer should confirm before closing anything._\n",
    );
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::test_support::{issue, issues_event};

    const ISSUE_OPENED: &str = include_str!("../../../../fixtures/events/issues.opened.json");
    const OPEN_ISSUES: &str = include_str!("../../../../fixtures/api/open_issues.json");

    fn fixtures() -> (IssuesEvent, Vec<Issue>) {
        (
            serde_json::from_str(ISSUE_OPENED).unwrap(),
            serde_json::from_str(OPEN_ISSUES).unwrap(),
        )
    }

    #[test]
    fn finds_similar_issue_and_ignores_self_and_pulls() {
        let (event, candidates) = fixtures();
        let found = find_duplicates(&event.issue, &candidates, 0.5, 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].number, 17);
        assert_eq!(found[0].score, 0.585);
    }

    #[test]
    fn plan_labels_and_comments() {
        let (event, candidates) = fixtures();
        let plan = duplicate_check(&DuplicateCheckConfig::default(), &event, &candidates);
        assert_eq!(
            plan.actions[0],
            Action::AddLabels {
                labels: vec!["possible-duplicate".into()]
            }
        );
        let Action::Comment { body } = &plan.actions[1] else {
            panic!("expected comment");
        };
        assert!(body.starts_with("<!-- issueanvil:duplicate-check -->"));
        assert!(body.contains(
            "- #17 Crash when loading config file with tab characters (similarity 0.58)"
        ));
    }

    #[test]
    fn high_threshold_finds_nothing() {
        let (event, candidates) = fixtures();
        let config = DuplicateCheckConfig {
            threshold: 0.9,
            ..Default::default()
        };
        assert!(duplicate_check(&config, &event, &candidates).is_noop());
    }

    #[test]
    fn existing_label_is_not_re_added() {
        let (mut event, candidates) = fixtures();
        event.issue.labels.push(crate::event::Label {
            name: "possible-duplicate".into(),
        });
        let plan = duplicate_check(&DuplicateCheckConfig::default(), &event, &candidates);
        assert!(matches!(plan.actions.as_slice(), [Action::Comment { .. }]));
    }

    #[test]
    fn ties_are_ordered_by_issue_number() {
        let new = issue(99, "login page broken", "", &[]);
        let candidates = [
            issue(5, "login page broken", "", &[]),
            issue(3, "login page broken", "", &[]),
        ];
        let numbers: Vec<u64> = find_duplicates(&new, &candidates, 0.1, 5)
            .iter()
            .map(|c| c.number)
            .collect();
        assert_eq!(numbers, [3, 5]);
    }

    #[test]
    fn candidate_titles_cannot_ping_people() {
        let new = issue(99, "login page broken for admins", "", &[]);
        let candidates = [issue(5, "login page broken for @admins", "", &[])];
        let plan = duplicate_check(
            &DuplicateCheckConfig::default(),
            &issues_event("opened", new),
            &candidates,
        );
        let Some(Action::Comment { body }) = plan.actions.last() else {
            panic!("expected comment");
        };
        assert!(!body.contains("@admins"));
    }

    #[test]
    fn only_opened_events_are_checked() {
        let (mut event, candidates) = fixtures();
        event.action = "edited".into();
        let plan = duplicate_check(&DuplicateCheckConfig::default(), &event, &candidates);
        assert!(plan.skipped.is_some());
    }
}
