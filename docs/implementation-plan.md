# Implementation Plan

IssueAnvil is built in small phases. Each phase ends with `cargo fmt`,
`cargo clippy -D warnings` and the full test suite passing, and is committed
separately.

| Phase | Scope | Status |
| ----- | ----- | ------ |
| 1 | Cargo workspace (`issueanvil-core`, `issueanvil-cli`), Apache-2.0 license, lints, CI workflow | Done |
| 2 | YAML config types, validation, generated JSON Schema with drift test, example config | Done |
| 3 | GitHub event and REST payload parsing, `Plan` output type, secret redaction, fixtures | Done |
| 4 | Deterministic rules engine: triage, duplicate check, PR summary, release notes | Done |
| 5 | CLI subcommands, dry-run JSON plans, structured logging, end-to-end tests | Done |
| 6 | Docs and packaging: README, CONTRIBUTING, SECURITY, threat model, `action.yml`, action smoke test | Done |
| 7 | GitHub API client trait, `reqwest` implementation, recorded mock, `--apply` executor, comment upsert via markers | Next |
| 8 | AI provider trait, mock provider, OpenAI provider behind the `openai` cargo feature, label allowlisting | Planned |
| 9 | Fetch duplicate candidates and merged PRs through the API; changelog file drafting | Planned |
| 10 | Prebuilt release binaries for the action, SHA-pinned actions, first tagged release | Planned |

## Design decisions

- **Plans, not side effects.** Rules return a serializable `Plan`. Dry run
  prints it; apply mode hands it to an executor. This keeps the rules pure and
  makes every behaviour testable from fixtures.
- **Deterministic core, optional AI.** AI may only refine or suggest within
  limits set by the deterministic config (for example an allowlist of labels).
- **Config without secrets.** Unknown fields are rejected; credentials come
  from the environment only.
- **Tolerant parsing.** Only needed payload fields are modeled; unknown fields
  are ignored.

## Out of scope

Web dashboard, autonomous merging, vector database, arbitrary code execution.
