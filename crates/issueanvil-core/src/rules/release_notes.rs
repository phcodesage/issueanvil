//! `release-notes`: group merged pull requests into Markdown sections.

use std::fmt::Write as _;

use super::text::sanitize_inline;
use crate::config::ReleaseNotesConfig;
use crate::event::PullRequest;
use crate::plan::{Command, Plan};

pub fn release_notes(config: &ReleaseNotesConfig, title: &str, pulls: &[PullRequest]) -> Plan {
    let command = Command::ReleaseNotes;
    if !config.enabled {
        return Plan::skipped(command, None, "release_notes is disabled in config");
    }

    let mut merged: Vec<&PullRequest> = pulls.iter().filter(|p| p.is_merged()).collect();
    merged.sort_by_key(|p| p.number);
    let unmerged = pulls.len() - merged.len();

    let mut sections: Vec<(&str, Vec<&PullRequest>)> = config
        .categories
        .iter()
        .map(|c| (c.title.as_str(), Vec::new()))
        .collect();
    let mut uncategorized = Vec::new();
    let mut excluded = 0;
    for pr in merged {
        if config.exclude_labels.iter().any(|l| pr.has_label(l)) {
            excluded += 1;
            continue;
        }
        match config
            .categories
            .iter()
            .position(|c| c.labels.iter().any(|l| pr.has_label(l)))
        {
            Some(i) => sections[i].1.push(pr),
            None => uncategorized.push(pr),
        }
    }
    sections.push((config.uncategorized_title.as_str(), uncategorized));

    let mut out = format!("## {}\n", sanitize_inline(title));
    for (heading, prs) in sections.iter().filter(|(_, prs)| !prs.is_empty()) {
        let _ = write!(out, "\n### {heading}\n\n");
        for pr in prs {
            let _ = write!(out, "- {} (#{})", sanitize_inline(&pr.title), pr.number);
            if let Some(user) = &pr.user {
                let _ = write!(out, " by @{}", login(&user.login));
            }
            out.push('\n');
        }
    }
    if sections.iter().all(|(_, prs)| prs.is_empty()) {
        out.push_str("\n_No notable changes._\n");
    }

    let mut plan = Plan::new(command, None);
    plan.notes.push(format!(
        "{} pull requests: {unmerged} not merged, {excluded} excluded by label",
        pulls.len()
    ));
    plan.output = Some(out);
    plan
}

/// GitHub logins contain only ASCII letters, digits and hyphens; app accounts
/// add a `[bot]` suffix. Anything else is dropped so a crafted payload cannot
/// inject Markdown.
fn login(raw: &str) -> String {
    let (name, suffix) = match raw.strip_suffix("[bot]") {
        Some(name) => (name, "[bot]"),
        None => (raw, ""),
    };
    let mut clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    clean.push_str(suffix);
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    const MERGED_PULLS: &str = include_str!("../../../../fixtures/api/merged_pulls.json");

    fn pulls() -> Vec<PullRequest> {
        serde_json::from_str(MERGED_PULLS).unwrap()
    }

    #[test]
    fn groups_fixture_into_sections() {
        let plan = release_notes(&ReleaseNotesConfig::default(), "v0.2.0", &pulls());
        let expected = "\
## v0.2.0

### Features

- Add release notes command (#10) by @alice
- Fix panic on empty issue body (#11) by @bob

### Documentation

- Update README install steps (#15) by @dave

### Other changes

- Refactor event loading (#12) by @alice
";
        assert_eq!(plan.output.as_deref(), Some(expected));
        assert_eq!(
            plan.notes,
            ["6 pull requests: 1 not merged, 1 excluded by label"]
        );
        assert!(plan.is_noop());
    }

    #[test]
    fn output_is_independent_of_input_order() {
        let config = ReleaseNotesConfig::default();
        let mut reversed = pulls();
        reversed.reverse();
        assert_eq!(
            release_notes(&config, "v1", &pulls()),
            release_notes(&config, "v1", &reversed)
        );
    }

    #[test]
    fn empty_release_says_so() {
        let plan = release_notes(&ReleaseNotesConfig::default(), "v1", &[]);
        assert_eq!(
            plan.output.as_deref(),
            Some("## v1\n\n_No notable changes._\n")
        );
    }

    #[test]
    fn crafted_login_cannot_inject_markdown() {
        assert_eq!(login("evil](https://x)"), "evilhttpsx");
        assert_eq!(login("dependabot[bot]"), "dependabot[bot]");
        assert_eq!(login("a[bot]b"), "abotb");
    }
}
