# Contributing to IssueAnvil

Thanks for helping. This project is built in small, testable phases; please
keep pull requests focused on one change.

## Development setup

You need Rust 1.85 or newer (`rustup` recommended).

```sh
cargo build
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

CI runs the same checks on Linux, macOS and Windows, plus an MSRV check, a
smoke test of the GitHub Action, and a secret scan.

## Repository layout

| Path                     | Purpose                                                  |
| ------------------------ | -------------------------------------------------------- |
| `crates/issueanvil-core` | Config, event parsing, rules engine. Pure, no I/O in rules |
| `crates/issueanvil-cli`  | `issueanvil` binary: argument parsing, logging, output   |
| `schema/`                | Generated JSON Schema for the config file                |
| `examples/`              | Example configuration                                    |
| `fixtures/`              | Sample GitHub event payloads and API responses           |
| `action.yml`             | GitHub Action wrapper                                    |
| `docs/`                  | Implementation plan and threat model                     |

## Ground rules

- **Deterministic first.** Rules must return the same plan for the same input.
  Sort anything that comes from a collection; do not depend on hash order,
  time, or randomness.
- **Commands return plans.** Rule functions build a `Plan`; they never call
  GitHub. Side effects belong to the executor.
- **Explain decisions.** Add a `notes` entry for each non-obvious decision.
- **Treat issue and PR content as untrusted.** Pass text that ends up in
  Markdown through `sanitize_inline` or `code_span`.
- **Never log or commit secrets.** Do not log issue bodies, config contents or
  environment values. Use fake tokens in tests; they must not match real
  credentials.
- **Minimal permissions.** New features must document the GitHub permissions
  they need.

## Changing the config

1. Edit the types in `crates/issueanvil-core/src/config.rs` and add validation
   plus a unit test.
2. Regenerate the schema:
   `ISSUEANVIL_UPDATE_SCHEMA=1 cargo test -p issueanvil-core --test config_schema`
3. Update `examples/issueanvil.yml` and the README if users are affected.

## Tests and fixtures

- Unit tests live next to the code; end-to-end CLI tests are in
  `crates/issueanvil-cli/tests/`.
- Fixtures under `fixtures/` are trimmed real payload shapes. Keep unknown
  fields in them so parsing stays tolerant of new GitHub fields.

## Commits and pull requests

- Write commit messages in the imperative mood explaining *why*.
- Add tests for new behaviour and bug fixes.
- By contributing you agree your work is licensed under Apache-2.0.
