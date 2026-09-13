//! `issue-triage`: label issues from keyword and pattern rules.

use super::text::{contains_phrase, words};
use crate::config::{IssueTriageConfig, LabelRule, MatchField, compile_pattern};
use crate::event::IssuesEvent;
use crate::plan::{Action, Command, Plan, Target};

const TRIGGER_ACTIONS: &[&str] = &["opened", "reopened", "edited"];

pub fn issue_triage(config: &IssueTriageConfig, event: &IssuesEvent) -> Plan {
    let command = Command::IssueTriage;
    let issue = &event.issue;
    let target = Some(Target {
        repository: event.repository.full_name.clone(),
        number: issue.number,
    });
    if !config.enabled {
        return Plan::skipped(command, target, "issue_triage is disabled in config");
    }
    if !TRIGGER_ACTIONS.contains(&event.action.as_str()) {
        return Plan::skipped(
            command,
            target,
            format!("issues.{} events are not triaged", event.action),
        );
    }
    if issue.is_pull_request() {
        return Plan::skipped(command, target, "target is a pull request");
    }

    let mut plan = Plan::new(command, target);
    let mut labels: Vec<String> = Vec::new();
    let mut matched = false;
    for rule in &config.rules {
        let Some(reason) = rule_match(rule, &issue.title, issue.body_text()) else {
            continue;
        };
        matched = true;
        if issue.has_label(&rule.label) || contains_label(&labels, &rule.label) {
            plan.notes
                .push(format!("{}: {reason} (label already present)", rule.label));
        } else if labels.len() >= config.max_labels {
            plan.notes.push(format!(
                "{}: {reason} (skipped, max_labels {} reached)",
                rule.label, config.max_labels
            ));
        } else {
            plan.notes.push(format!("{}: {reason}", rule.label));
            labels.push(rule.label.clone());
        }
    }

    // Fallback labels only go on issues nobody has labeled yet.
    if !matched && issue.labels.is_empty() {
        for label in &config.fallback_labels {
            if labels.len() < config.max_labels && !contains_label(&labels, label) {
                labels.push(label.clone());
            }
        }
        if !labels.is_empty() {
            plan.notes
                .push("no rule matched; applying fallback labels".to_owned());
        }
    }

    if !labels.is_empty() {
        plan.actions.push(Action::AddLabels { labels });
    }
    plan
}

fn contains_label(labels: &[String], name: &str) -> bool {
    labels
        .iter()
        .any(|l| l.to_lowercase() == name.to_lowercase())
}

/// Describes the first keyword or pattern of `rule` that matches, if any.
fn rule_match(rule: &LabelRule, title: &str, body: &str) -> Option<String> {
    for field in &rule.fields {
        let (name, text) = match field {
            MatchField::Title => ("title", title),
            MatchField::Body => ("body", body),
        };
        let text_words = words(text);
        if let Some(keyword) = rule
            .keywords
            .iter()
            .find(|k| contains_phrase(&text_words, &words(k)))
        {
            return Some(format!("keyword {keyword:?} in {name}"));
        }
        if let Some(pattern) = rule
            .patterns
            .iter()
            .find(|p| compile_pattern(p).is_ok_and(|re| re.is_match(text)))
        {
            return Some(format!("pattern {pattern:?} in {name}"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::rules::test_support::{issue, issues_event};

    fn config() -> IssueTriageConfig {
        Config::from_yaml_str(
            r"
version: 1
issue_triage:
  fallback_labels: [needs-triage]
  max_labels: 2
  rules:
    - label: bug
      keywords: [crash, error]
    - label: enhancement
      keywords: [feature request]
      patterns: ['^\[feature\]']
      fields: [title]
    - label: documentation
      keywords: [docs, readme]
",
        )
        .unwrap()
        .issue_triage
    }

    fn labels(plan: &Plan) -> Vec<String> {
        match plan.actions.as_slice() {
            [] => Vec::new(),
            [Action::AddLabels { labels }] => labels.clone(),
            other => panic!("unexpected actions {other:?}"),
        }
    }

    #[test]
    fn keyword_in_body_adds_label_with_reason() {
        let plan = issue_triage(
            &config(),
            &issues_event(
                "opened",
                issue(1, "Something odd", "It shows an Error!", &[]),
            ),
        );
        assert_eq!(labels(&plan), ["bug"]);
        assert_eq!(plan.notes, [r#"bug: keyword "error" in body"#]);
    }

    #[test]
    fn keywords_match_whole_words_only() {
        let plan = issue_triage(
            &config(),
            &issues_event("opened", issue(1, "Terror of errors", "", &["question"])),
        );
        assert!(plan.is_noop());
    }

    #[test]
    fn title_only_rules_ignore_body() {
        let cfg = config();
        let in_title = issue_triage(
            &cfg,
            &issues_event("opened", issue(1, "[Feature] dark mode", "", &[])),
        );
        assert_eq!(labels(&in_title), ["enhancement"]);
        let in_body = issue_triage(
            &cfg,
            &issues_event(
                "opened",
                issue(1, "Dark mode", "[feature] feature request", &["x"]),
            ),
        );
        assert!(in_body.is_noop());
    }

    #[test]
    fn existing_labels_are_not_re_added() {
        let plan = issue_triage(
            &config(),
            &issues_event("edited", issue(1, "Crash in docs", "", &["BUG"])),
        );
        assert_eq!(labels(&plan), ["documentation"]);
        assert!(plan.notes[0].contains("already present"));
    }

    #[test]
    fn max_labels_caps_additions() {
        let plan = issue_triage(
            &config(),
            &issues_event("opened", issue(1, "[feature] crash in readme", "", &[])),
        );
        assert_eq!(labels(&plan), ["bug", "enhancement"]);
        assert!(plan.notes[2].contains("max_labels 2 reached"));
    }

    #[test]
    fn fallback_only_for_unmatched_unlabeled_issues() {
        let cfg = config();
        let unlabeled = issue_triage(&cfg, &issues_event("opened", issue(1, "Hello", "", &[])));
        assert_eq!(labels(&unlabeled), ["needs-triage"]);
        let labeled = issue_triage(
            &cfg,
            &issues_event("opened", issue(1, "Hello", "", &["question"])),
        );
        assert!(labeled.is_noop());
    }

    #[test]
    fn skips_irrelevant_events() {
        let cfg = config();
        let closed = issue_triage(&cfg, &issues_event("closed", issue(1, "crash", "", &[])));
        assert_eq!(
            closed.skipped.as_deref(),
            Some("issues.closed events are not triaged")
        );

        let mut pr = issue(1, "crash", "", &[]);
        pr.pull_request = Some(serde_json::json!({}));
        assert!(
            issue_triage(&cfg, &issues_event("opened", pr))
                .skipped
                .is_some()
        );

        let disabled = IssueTriageConfig {
            enabled: false,
            ..cfg
        };
        let plan = issue_triage(
            &disabled,
            &issues_event("opened", issue(1, "crash", "", &[])),
        );
        assert!(plan.skipped.is_some() && plan.is_noop());
    }
}
