# Security Policy

## Supported versions

IssueAnvil is pre-1.0. Security fixes are made on the `main` branch and in the
latest release.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report privately through GitHub's
[private vulnerability reporting](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability)
on this repository (Security tab, "Report a vulnerability"). Include:

- affected version or commit,
- a description of the issue and its impact,
- steps to reproduce, ideally with a sample event payload or config.

We aim to acknowledge reports within 5 business days and to agree a disclosure
timeline with you before publishing a fix.

## Scope

Especially relevant reports include:

- tokens, API keys or other secrets appearing in logs, plan output, comments
  or release notes;
- issue, pull request or config content that can cause IssueAnvil to run
  commands, reach unintended hosts, or mention/notify users unexpectedly;
- the GitHub Action requesting or using broader permissions than documented;
- denial of service through crafted events or configs (for example
  pathological regular expressions or oversized payloads).

## Our commitments

- No credentials are stored in the repository or accepted in config files.
- Secrets are read from environment variables only and are redacted from all
  output.
- IssueAnvil never checks out or executes pull request code.
- The rules engine does not execute user supplied code; regex patterns use a
  linear-time engine with a size limit.

See [docs/threat-model.md](docs/threat-model.md) for the full analysis.
