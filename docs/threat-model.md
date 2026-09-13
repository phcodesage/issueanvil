# IssueAnvil Threat Model

Status: living document, updated each phase. Last reviewed for phase 5 (CLI,
dry-run only).

## System overview

```
 GitHub event ──► GitHub Actions runner ──► issueanvil CLI ──► Plan (JSON)
 (issue/PR text,       (GITHUB_TOKEN,          │                  │
  untrusted)            OPENAI_API_KEY)        │ reads            ▼ (phase 6)
                                               ▼              GitHub REST API
                                   .github/issueanvil.yml     (labels, comments)
                                   (repo maintainers)
                                               │ (phase 7, optional)
                                               ▼
                                          AI provider API
```

## Assets

| Asset                         | Why it matters                                   |
| ----------------------------- | ------------------------------------------------ |
| `GITHUB_TOKEN` / app tokens   | Write access to issues, PRs, possibly contents   |
| AI provider API keys          | Billing abuse, data exfiltration                 |
| Repository issue/PR data      | Private repos: confidential content              |
| Maintainer and user attention | Spam comments, mass mentions, wrong labels       |
| Runner integrity              | Code execution could steal tokens                |

## Actors and trust

| Actor                     | Trust     | Controls                                   |
| ------------------------- | --------- | ------------------------------------------ |
| Maintainers               | Trusted   | Config file, workflow file, secrets        |
| Issue/PR authors (anyone) | Untrusted | Titles, bodies, branch names, labels*      |
| Fork PR authors           | Untrusted | All of the above, plus PR code             |
| GitHub API                | Trusted   | Event payloads, API responses              |
| AI provider               | Semi      | Generated text (phase 7)                   |

\* Labels can only be set by users with triage access, but their names appear
in untrusted contexts.

## Trust boundaries

1. Event payload → CLI: all text fields are attacker controlled.
2. CLI → GitHub API: output is published publicly.
3. CLI → AI provider: data leaves GitHub (phase 7).
4. Workflow → action: inputs flow into a shell step.

## Threats and mitigations

| # | Threat | Mitigation | Status |
| - | ------ | ---------- | ------ |
| T1 | Token leaks into logs or plan output | Logs hold only ids and counts; token formats and secret env values are redacted from stdout, stderr and errors; test asserts no leak at `-vv` | Implemented |
| T2 | Secrets committed in config | `deny_unknown_fields` rejects `api_key`, `token` etc.; `.gitignore` covers `.env`; CI secret scan | Implemented |
| T3 | Shell injection via action inputs or issue text | Inputs passed as env vars, bash arrays, no `${{ }}` in scripts; the CLI never spawns processes | Implemented |
| T4 | Running untrusted PR code with privileged token (`pull_request_target`) | IssueAnvil only reads event metadata and never checks out PR code; docs warn against checking out PR head | Implemented (docs) |
| T5 | Mass mention / notification spam via echoed titles | `sanitize_inline` defuses `@mentions`; logins in release notes are filtered to valid characters | Implemented |
| T6 | Markdown/HTML injection, spoofing IssueAnvil comment markers | `<` escaped, whitespace collapsed, lengths capped, code spans escape backticks and pipes | Implemented |
| T7 | Workflow command injection via stdout (`::set-env` style) | Plan is emitted as JSON where every line starts with whitespace or a quote, or written to a file | Implemented |
| T8 | ReDoS from config regexes | Rust `regex` is linear time; compiled size limited to 1 MiB | Implemented |
| T9 | Resource exhaustion from huge payloads/configs | Event files capped at 25 MiB, config at 256 KiB | Implemented |
| T10 | Excessive token permissions | Per-command minimal permissions documented; dry-run needs `contents: read` only | Implemented (docs) |
| T11 | Unintended writes to GitHub | Dry run is the default; `--apply` currently refuses to run | Implemented |
| T12 | Comment spam on repeated events | Hidden per-command markers to update instead of re-post | Planned (phase 6) |
| T13 | Prompt injection through issue text into AI output | AI output treated as untrusted and sanitized; AI may only suggest labels from the config allowlist; never grants actions | Planned (phase 7) |
| T14 | Private repo data sent to AI provider | Provider disabled by default, feature gated at compile time, input truncated to `max_input_chars` | Planned (phase 7) |
| T15 | Supply chain compromise of dependencies or actions | `Cargo.lock` with `--locked`; pin third-party actions to SHAs before 1.0; dependency review | Partial |
| T16 | Action consumers tracking a mutable ref | README recommends pinning to a commit SHA | Implemented (docs) |

## Explicit non-goals (for now)

No web dashboard, no autonomous merging or closing, no vector database, and no
execution of user supplied code or plugins. Each would substantially expand
the attack surface and needs its own review before being added.
