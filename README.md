# IssueAnvil

IssueAnvil is a Rust CLI and GitHub Action that helps open-source maintainers
with repetitive project housekeeping:

| Command           | What it does                                                         |
| ----------------- | -------------------------------------------------------------------- |
| `issue-triage`    | Labels issues using keyword and regex rules from your config         |
| `duplicate-check` | Finds existing issues similar to a newly opened one                  |
| `pr-summary`      | Posts a metadata summary of a pull request (size, branch, linked issues) |
| `release-notes`   | Groups merged pull requests into Markdown release notes              |

Every decision comes from a **deterministic rules engine**: the same config and
input always produce the same result, with a note explaining each choice. AI
assistance is planned as an optional, feature-gated add-on, never a requirement.

> **Status: early development.** Commands currently run in **dry-run mode
> only**: they print a JSON plan of what they would do. Writing labels and
> comments back to GitHub (`--apply`) lands in the next phase. See
> [docs/implementation-plan.md](docs/implementation-plan.md).

## Quick start (CLI)

```sh
cargo install --path crates/issueanvil-cli

issueanvil --config examples/issueanvil.yml \
  issue-triage --event fixtures/events/issues.opened.json
```

```json
{
  "dry_run": true,
  "command": "issue-triage",
  "target": { "repository": "octo-org/octo-repo", "number": 42 },
  "actions": [{ "type": "add_labels", "labels": ["bug"] }],
  "notes": ["bug: keyword \"crash\" in title"]
}
```

Other commands:

```sh
issueanvil duplicate-check --event fixtures/events/issues.opened.json \
  --candidates fixtures/api/open_issues.json
issueanvil pr-summary --event fixtures/events/pull_request.opened.json
issueanvil release-notes --title v0.2.0 --pulls fixtures/api/merged_pulls.json
issueanvil validate-config --config .github/issueanvil.yml
issueanvil schema > issueanvil.schema.json
```

Global flags: `--config`, `--output <file>`, `--log-format text|json`,
`-v`/`-vv`, and `--apply` (not implemented yet). Logs go to stderr; the plan
goes to stdout or `--output`.

## GitHub Action

```yaml
name: Triage
on:
  issues:
    types: [opened, reopened, edited]

permissions:
  contents: read   # read .github/issueanvil.yml

jobs:
  triage:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          persist-credentials: false
      - id: anvil
        uses: phcodesage/issueanvil@main  # pin to a commit SHA in production
        with:
          command: issue-triage
      - run: cat "${{ steps.anvil.outputs.plan-path }}"
```

The action builds IssueAnvil from source on the runner (Linux and macOS
runners; prebuilt binaries are planned).

### Permissions

Grant only what the command needs. In dry-run mode `contents: read` is enough
for every command. Once `--apply` ships:

| Command           | Permissions                          |
| ----------------- | ------------------------------------ |
| `issue-triage`    | `issues: write`                      |
| `duplicate-check` | `issues: write`                      |
| `pr-summary`      | `pull-requests: write`               |
| `release-notes`   | `contents: read` (draft releases will need `contents: write`) |

`pr-summary` never checks out or runs pull request code, so it can be used with
`pull_request_target` for fork PRs **as long as your workflow does not check out
the PR head**. See the [threat model](docs/threat-model.md).

## Configuration

Put the config at `.github/issueanvil.yml`. Start from
[`examples/issueanvil.yml`](examples/issueanvil.yml); the full
[JSON Schema](schema/issueanvil.schema.json) enables editor completion:

```yaml
# yaml-language-server: $schema=https://raw.githubusercontent.com/phcodesage/issueanvil/main/schema/issueanvil.schema.json
version: 1
issue_triage:
  fallback_labels: [needs-triage]
  rules:
    - label: bug
      keywords: [crash, panic, regression]
```

Unknown keys are rejected, so credentials can never be configured in the file
by mistake. Tokens and API keys are read only from environment variables.

## Security

Structured logs contain identifiers and counts, never issue text or tokens.
Known token formats and the values of secret environment variables are redacted
from all output. Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
