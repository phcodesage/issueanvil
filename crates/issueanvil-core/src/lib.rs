//! IssueAnvil core library.
//!
//! Contains everything that does not touch the process environment directly:
//! configuration, GitHub event parsing, and the deterministic rules engine.

pub mod config;
pub mod event;
pub mod plan;
pub mod redact;
pub mod rules;

/// Crate version, reported by the CLI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::VERSION.is_empty());
    }
}
