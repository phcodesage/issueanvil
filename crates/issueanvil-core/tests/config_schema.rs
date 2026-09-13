//! Keeps the committed JSON Schema and example config in sync with the code.
//!
//! Regenerate the schema with:
//! `ISSUEANVIL_UPDATE_SCHEMA=1 cargo test -p issueanvil-core --test config_schema`

use std::path::PathBuf;

use issueanvil_core::config::{Config, json_schema};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn committed_schema_matches_config_types() {
    let path = repo_root().join("schema/issueanvil.schema.json");
    let generated = json_schema();
    if std::env::var_os("ISSUEANVIL_UPDATE_SCHEMA").is_some() {
        std::fs::write(&path, &generated).unwrap();
        return;
    }
    let committed = std::fs::read_to_string(&path)
        .expect("schema file missing; run with ISSUEANVIL_UPDATE_SCHEMA=1")
        .replace("\r\n", "\n");
    assert!(
        committed == generated,
        "schema/issueanvil.schema.json is stale; run with ISSUEANVIL_UPDATE_SCHEMA=1"
    );
}

#[test]
fn example_config_is_valid() {
    let config = Config::load(&repo_root().join("examples/issueanvil.yml")).unwrap();
    assert_eq!(config.issue_triage.rules.len(), 3);
    assert_eq!(config.release_notes.categories.len(), 3);
}
