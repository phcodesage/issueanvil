//! Repository configuration, normally stored at `.github/issueanvil.yml`.
//!
//! The config is intentionally free of secrets: unknown fields are rejected,
//! so a stray `api_key` or `token` entry fails loudly instead of being used.
//! Credentials are only ever read from the environment.

use std::path::Path;

use regex::{Regex, RegexBuilder};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Default location of the config file, relative to the repository root.
pub const DEFAULT_CONFIG_PATH: &str = ".github/issueanvil.yml";
/// The only config format version this release understands.
pub const SUPPORTED_VERSION: u32 = 1;
/// Refuse config files larger than this to bound parsing cost.
pub const MAX_CONFIG_BYTES: u64 = 256 * 1024;
/// GitHub's own label name limit.
pub const MAX_LABEL_LEN: usize = 50;
const MAX_REGEX_SIZE: usize = 1 << 20;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("config file {path} is larger than {MAX_CONFIG_BYTES} bytes")]
    TooLarge { path: String },
    #[error("invalid config YAML: {0}")]
    Parse(#[from] serde_yaml_ng::Error),
    #[error("invalid config: {0}")]
    Invalid(String),
}

/// Top-level IssueAnvil configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Config format version. Must be `1`.
    pub version: u32,
    #[serde(default)]
    pub issue_triage: IssueTriageConfig,
    #[serde(default)]
    pub duplicate_check: DuplicateCheckConfig,
    #[serde(default)]
    pub pr_summary: PrSummaryConfig,
    #[serde(default)]
    pub release_notes: ReleaseNotesConfig,
    #[serde(default)]
    pub ai: AiConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: SUPPORTED_VERSION,
            issue_triage: IssueTriageConfig::default(),
            duplicate_check: DuplicateCheckConfig::default(),
            pr_summary: PrSummaryConfig::default(),
            release_notes: ReleaseNotesConfig::default(),
            ai: AiConfig::default(),
        }
    }
}

/// Keyword and pattern based issue labeling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct IssueTriageConfig {
    pub enabled: bool,
    /// Rules evaluated in order; every matching rule contributes its label.
    pub rules: Vec<LabelRule>,
    /// Labels applied when no rule matches.
    pub fallback_labels: Vec<String>,
    /// Upper bound on labels added to a single issue.
    #[schemars(range(min = 1))]
    pub max_labels: usize,
}

impl Default for IssueTriageConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rules: Vec::new(),
            fallback_labels: Vec::new(),
            max_labels: 5,
        }
    }
}

/// Adds `label` when any keyword or pattern matches the selected fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LabelRule {
    pub label: String,
    /// Case-insensitive whole-word (or whole-phrase) matches.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Case-insensitive regular expressions (Rust `regex` syntax, linear time).
    #[serde(default)]
    pub patterns: Vec<String>,
    /// Which parts of the issue to inspect.
    #[serde(default = "default_match_fields")]
    pub fields: Vec<MatchField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MatchField {
    Title,
    Body,
}

fn default_match_fields() -> Vec<MatchField> {
    vec![MatchField::Title, MatchField::Body]
}

/// Similarity based duplicate issue detection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct DuplicateCheckConfig {
    pub enabled: bool,
    /// Minimum similarity score (0, 1] for an issue to be reported.
    pub threshold: f64,
    /// Maximum number of candidate duplicates to report.
    #[schemars(range(min = 1))]
    pub max_results: usize,
    /// Label added when at least one likely duplicate is found.
    pub label: Option<String>,
}

impl Default for DuplicateCheckConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold: 0.5,
            max_results: 3,
            label: Some("possible-duplicate".to_owned()),
        }
    }
}

/// Deterministic pull request summaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct PrSummaryConfig {
    pub enabled: bool,
    /// PRs with at least this many changed lines are flagged as large.
    #[schemars(range(min = 1))]
    pub large_pr_lines: u64,
}

impl Default for PrSummaryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            large_pr_lines: 500,
        }
    }
}

/// Release notes and changelog drafting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct ReleaseNotesConfig {
    pub enabled: bool,
    /// Sections in output order; a PR lands in the first matching section.
    pub categories: Vec<ReleaseCategory>,
    /// PRs carrying any of these labels are left out.
    pub exclude_labels: Vec<String>,
    /// Section title for PRs that match no category.
    pub uncategorized_title: String,
}

impl Default for ReleaseNotesConfig {
    fn default() -> Self {
        let category = |title: &str, labels: &[&str]| ReleaseCategory {
            title: title.to_owned(),
            labels: labels.iter().map(|l| (*l).to_owned()).collect(),
        };
        Self {
            enabled: true,
            categories: vec![
                category("Features", &["enhancement", "feature"]),
                category("Bug fixes", &["bug"]),
                category("Documentation", &["documentation"]),
            ],
            exclude_labels: vec!["skip-changelog".to_owned()],
            uncategorized_title: "Other changes".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseCategory {
    pub title: String,
    pub labels: Vec<String>,
}

/// Optional AI assistance. Credentials never live here; they come from the
/// environment (for example `OPENAI_API_KEY`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct AiConfig {
    pub provider: AiProviderKind,
    /// Provider specific model name.
    pub model: Option<String>,
    /// Issue or PR text beyond this many characters is truncated before
    /// being sent to a provider.
    #[schemars(range(min = 1))]
    pub max_input_chars: usize,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::None,
            model: None,
            max_input_chars: 8_000,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AiProviderKind {
    #[default]
    None,
    Mock,
    Openai,
}

impl Config {
    /// Parses and validates a config from YAML text.
    pub fn from_yaml_str(yaml: &str) -> Result<Self, ConfigError> {
        let config: Config = serde_yaml_ng::from_str(yaml)?;
        config.validate()?;
        Ok(config)
    }

    /// Reads, parses and validates a config file.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let display = path.display().to_string();
        let io_err = |source| ConfigError::Io {
            path: display.clone(),
            source,
        };
        let len = std::fs::metadata(path).map_err(io_err)?.len();
        if len > MAX_CONFIG_BYTES {
            return Err(ConfigError::TooLarge { path: display });
        }
        let text = std::fs::read_to_string(path).map_err(io_err)?;
        Self::from_yaml_str(&text)
    }

    /// Checks semantic constraints the type system cannot express.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.version != SUPPORTED_VERSION {
            return invalid(format!(
                "unsupported version {} (expected {SUPPORTED_VERSION})",
                self.version
            ));
        }

        let triage = &self.issue_triage;
        if triage.max_labels == 0 {
            return invalid("issue_triage.max_labels must be at least 1");
        }
        for (i, rule) in triage.rules.iter().enumerate() {
            let at = format!("issue_triage.rules[{i}]");
            check_label(&rule.label, &format!("{at}.label"))?;
            if rule.keywords.is_empty() && rule.patterns.is_empty() {
                return invalid(format!("{at} needs at least one keyword or pattern"));
            }
            if rule.fields.is_empty() {
                return invalid(format!("{at}.fields must not be empty"));
            }
            if rule.keywords.iter().any(|k| k.trim().is_empty()) {
                return invalid(format!("{at}.keywords must not contain blank entries"));
            }
            if let Some(keyword) = rule
                .keywords
                .iter()
                .find(|k| !k.chars().any(char::is_alphanumeric))
            {
                return invalid(format!(
                    "{at}.keywords: {keyword:?} has no letters or digits and can never match"
                ));
            }
            for pattern in &rule.patterns {
                compile_pattern(pattern)
                    .map_err(|e| ConfigError::Invalid(format!("{at}.patterns: {e}")))?;
            }
        }
        check_labels(&triage.fallback_labels, "issue_triage.fallback_labels")?;

        let dup = &self.duplicate_check;
        if !(dup.threshold > 0.0 && dup.threshold <= 1.0) {
            return invalid("duplicate_check.threshold must be in (0, 1]");
        }
        if dup.max_results == 0 {
            return invalid("duplicate_check.max_results must be at least 1");
        }
        if let Some(label) = &dup.label {
            check_label(label, "duplicate_check.label")?;
        }

        if self.pr_summary.large_pr_lines == 0 {
            return invalid("pr_summary.large_pr_lines must be at least 1");
        }

        let notes = &self.release_notes;
        for (i, category) in notes.categories.iter().enumerate() {
            let at = format!("release_notes.categories[{i}]");
            if category.title.trim().is_empty() {
                return invalid(format!("{at}.title must not be blank"));
            }
            if category.labels.is_empty() {
                return invalid(format!("{at}.labels must not be empty"));
            }
            check_labels(&category.labels, &format!("{at}.labels"))?;
        }
        check_labels(&notes.exclude_labels, "release_notes.exclude_labels")?;
        if notes.uncategorized_title.trim().is_empty() {
            return invalid("release_notes.uncategorized_title must not be blank");
        }

        if self.ai.max_input_chars == 0 {
            return invalid("ai.max_input_chars must be at least 1");
        }
        Ok(())
    }
}

/// Compiles a user supplied rule pattern with the limits IssueAnvil uses.
pub fn compile_pattern(pattern: &str) -> Result<Regex, regex::Error> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .size_limit(MAX_REGEX_SIZE)
        .build()
}

/// JSON Schema for [`Config`], pretty printed with a trailing newline.
pub fn json_schema() -> String {
    let schema = schemars::schema_for!(Config);
    let mut out = serde_json::to_string_pretty(&schema).expect("schema serializes");
    out.push('\n');
    out
}

fn invalid<T>(msg: impl Into<String>) -> Result<T, ConfigError> {
    Err(ConfigError::Invalid(msg.into()))
}

fn check_labels(labels: &[String], at: &str) -> Result<(), ConfigError> {
    labels.iter().try_for_each(|l| check_label(l, at))
}

fn check_label(label: &str, at: &str) -> Result<(), ConfigError> {
    if label.trim().is_empty() {
        return invalid(format!("{at}: label must not be blank"));
    }
    if label.chars().count() > MAX_LABEL_LEN {
        return invalid(format!(
            "{at}: label {label:?} is longer than {MAX_LABEL_LEN} characters"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(yaml: &str) -> String {
        Config::from_yaml_str(yaml).unwrap_err().to_string()
    }

    #[test]
    fn minimal_config_uses_defaults() {
        let config = Config::from_yaml_str("version: 1").unwrap();
        assert_eq!(config, Config::default());
        assert!(config.issue_triage.enabled);
        assert_eq!(config.ai.provider, AiProviderKind::None);
    }

    #[test]
    fn rule_fields_default_to_title_and_body() {
        let config = Config::from_yaml_str(
            "version: 1\nissue_triage:\n  rules:\n    - label: bug\n      keywords: [crash]\n",
        )
        .unwrap();
        assert_eq!(
            config.issue_triage.rules[0].fields,
            vec![MatchField::Title, MatchField::Body]
        );
    }

    #[test]
    fn rejects_secret_like_unknown_fields() {
        assert!(
            err("version: 1\nai:\n  provider: openai\n  api_key: sk-test\n").contains("api_key")
        );
        assert!(err("version: 1\ntoken: ghp_x\n").contains("token"));
    }

    #[test]
    fn rejects_unsupported_version() {
        assert!(err("version: 2").contains("unsupported version 2"));
    }

    #[test]
    fn rejects_rule_without_matchers() {
        assert!(
            err("version: 1\nissue_triage:\n  rules:\n    - label: bug\n")
                .contains("at least one keyword or pattern")
        );
    }

    #[test]
    fn rejects_invalid_regex() {
        let e =
            err("version: 1\nissue_triage:\n  rules:\n    - label: bug\n      patterns: ['(']\n");
        assert!(e.contains("issue_triage.rules[0].patterns"), "{e}");
    }

    #[test]
    fn rejects_keywords_without_words() {
        let e =
            err("version: 1\nissue_triage:\n  rules:\n    - label: bug\n      keywords: ['++']\n");
        assert!(e.contains("can never match"), "{e}");
    }

    #[test]
    fn rejects_out_of_range_threshold() {
        assert!(err("version: 1\nduplicate_check:\n  threshold: 0\n").contains("threshold"));
        assert!(err("version: 1\nduplicate_check:\n  threshold: 1.5\n").contains("threshold"));
    }

    #[test]
    fn rejects_overlong_and_blank_labels() {
        let long = "x".repeat(MAX_LABEL_LEN + 1);
        assert!(
            err(&format!(
                "version: 1\nissue_triage:\n  fallback_labels: [{long}]\n"
            ))
            .contains("longer than")
        );
        assert!(err("version: 1\nissue_triage:\n  fallback_labels: ['  ']\n").contains("blank"));
    }

    #[test]
    fn rejects_empty_release_category() {
        assert!(
            err("version: 1\nrelease_notes:\n  categories:\n    - title: Features\n      labels: []\n")
                .contains("labels must not be empty")
        );
    }

    #[test]
    fn load_rejects_oversized_file() {
        let dir = std::env::temp_dir().join(format!("issueanvil-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.yml");
        std::fs::write(&path, vec![b'#'; MAX_CONFIG_BYTES as usize + 1]).unwrap();
        assert!(matches!(
            Config::load(&path),
            Err(ConfigError::TooLarge { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
