//! Text helpers shared by the rules.

use std::collections::BTreeSet;

use crate::redact::redact;

const STOP_WORDS: &[&str] = &[
    "after", "and", "are", "before", "but", "can", "cannot", "does", "doesn", "for", "from", "has",
    "have", "into", "not", "should", "that", "the", "their", "there", "this", "use", "using",
    "was", "what", "when", "which", "while", "will", "with", "would",
];
const MAX_INLINE_CHARS: usize = 200;

/// Lowercased alphanumeric words; punctuation separates words.
pub fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `phrase` occurs in `haystack` as a contiguous run of words.
pub fn contains_phrase(haystack: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty() && haystack.windows(phrase.len()).any(|w| w == phrase)
}

/// Distinctive words used for similarity scoring.
pub fn significant_words(text: &str) -> BTreeSet<String> {
    words(text)
        .into_iter()
        .filter(|w| w.chars().count() >= 3 && !STOP_WORDS.contains(&w.as_str()))
        .collect()
}

/// Jaccard similarity of two word sets, in [0, 1].
pub fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f64 / union as f64
}

/// Redacts secrets, collapses whitespace to single spaces and truncates.
fn collapse(text: &str) -> String {
    let collapsed = redact(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.chars().count() > MAX_INLINE_CHARS {
        let mut cut: String = collapsed.chars().take(MAX_INLINE_CHARS).collect();
        cut.push('…');
        return cut;
    }
    collapsed
}

/// Makes untrusted single-line text safe to embed in Markdown IssueAnvil
/// posts: secrets redacted, newlines removed, HTML (including our own comment
/// markers) escaped, and @mentions defused so nobody is pinged.
pub fn sanitize_inline(text: &str) -> String {
    collapse(text)
        .replace('<', "&lt;")
        .replace('@', "@\u{200B}")
}

/// Untrusted text rendered as a Markdown code span, safe inside tables.
pub fn code_span(text: &str) -> String {
    format!("`{}`", collapse(text).replace('`', "'").replace('|', "\\|"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str) -> Vec<String> {
        words(text)
    }

    #[test]
    fn phrase_matching_respects_word_boundaries() {
        let hay = w("This is a Feature-Request: the app errors out");
        assert!(contains_phrase(&hay, &w("feature request")));
        assert!(!contains_phrase(&hay, &w("error")));
        assert!(!contains_phrase(&hay, &w("")));
    }

    #[test]
    fn jaccard_bounds() {
        let a = significant_words("crash loading config");
        let b = significant_words("config crash loading");
        assert_eq!(jaccard(&a, &b), 1.0);
        assert_eq!(jaccard(&a, &significant_words("dark mode")), 0.0);
        assert_eq!(jaccard(&BTreeSet::new(), &BTreeSet::new()), 0.0);
    }

    #[test]
    fn stop_words_and_short_words_are_ignored() {
        let words = significant_words("the app is on fire when it runs");
        assert_eq!(
            words.into_iter().collect::<Vec<_>>(),
            ["app", "fire", "runs"]
        );
    }

    #[test]
    fn sanitize_inline_defuses_markdown_hazards() {
        let out = sanitize_inline(
            "ping @maintainers\n<!-- issueanvil:pr-summary --> ghp_abcdefghijklmnopqrstuvwxyz",
        );
        assert!(!out.contains('\n'));
        assert!(!out.contains("@maintainers"));
        assert!(!out.contains("<!--"));
        assert!(out.contains("[REDACTED]"));
    }

    #[test]
    fn long_text_is_truncated() {
        let out = sanitize_inline(&"a".repeat(500));
        assert_eq!(out.chars().count(), MAX_INLINE_CHARS + 1);
    }

    #[test]
    fn code_span_escapes_backticks_and_pipes() {
        assert_eq!(code_span("a`b|c"), "`a'b\\|c`");
    }
}
