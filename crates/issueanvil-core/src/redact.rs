//! Secret redaction for anything IssueAnvil logs or writes back to GitHub.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

pub const REDACTED: &str = "[REDACTED]";

/// Shortest exact secret value [`redact_values`] will replace; shorter values
/// would mangle ordinary text.
const MIN_SECRET_LEN: usize = 8;

static TOKEN_PATTERNS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
          \bgh[pousr]_[A-Za-z0-9]{20,}          # GitHub classic and app tokens
        | \bgithub_pat_[A-Za-z0-9_]{20,}        # GitHub fine-grained tokens
        | \bsk-[A-Za-z0-9_-]{20,}               # OpenAI style API keys
        | (?i:\bbearer)\s+[A-Za-z0-9._~+/=-]{8,} # Authorization header values
        ",
    )
    .expect("token patterns compile")
});

/// Replaces well-known token formats with [`REDACTED`].
pub fn redact(input: &str) -> Cow<'_, str> {
    TOKEN_PATTERNS.replace_all(input, REDACTED)
}

/// Replaces known token formats and any exact occurrence of `secrets`.
pub fn redact_values(input: &str, secrets: &[String]) -> String {
    let mut out = redact(input).into_owned();
    for secret in secrets.iter().filter(|s| s.len() >= MIN_SECRET_LEN) {
        if out.contains(secret.as_str()) {
            out = out.replace(secret.as_str(), REDACTED);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_known_token_formats() {
        let text = "ghp_abcdefghijklmnopqrstuvwxyz0123 github_pat_11ABCDEFG_abcdefghijklmnop \
                    sk-proj-abcdefghijklmnopqrstuv Authorization: Bearer abc.def.ghi";
        let out = redact(text);
        assert!(!out.contains("ghp_"), "{out}");
        assert!(!out.contains("github_pat_"), "{out}");
        assert!(!out.contains("sk-proj"), "{out}");
        assert!(!out.contains("abc.def.ghi"), "{out}");
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        let text = "the task-list sk- prefix and ghp_short are fine";
        assert!(matches!(redact(text), Cow::Borrowed(_)));
    }

    #[test]
    fn redacts_exact_values_but_ignores_short_ones() {
        let secrets = vec!["s3cr3t-value-123".to_owned(), "abc".to_owned()];
        let out = redact_values("key=s3cr3t-value-123 abc", &secrets);
        assert_eq!(out, "key=[REDACTED] abc");
    }
}
