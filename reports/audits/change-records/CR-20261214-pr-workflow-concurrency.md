# Change Record: CR-20261214-pr-workflow-concurrency

**Language:** English | [Deutsch](CR-20261214-pr-workflow-concurrency.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-pr-workflow-concurrency |
| Date (UTC) | 2026-12-14 |
| Base revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation and problem statement

Five workflows launched from both an unrestricted push and a pull-request update. Consecutive PR revisions could also leave earlier runs consuming capacity.

## Acceptance criteria

A normal PR branch update launches a workflow only through the pull-request event. A newer run supersedes earlier runs of the same workflow and PR. Other PRs, master, manual runs and scheduled runs are not canceled by this policy.

## Implementation decision and rationale

Restrict the five unrestricted push triggers to master. Group all 23 ordinary PR workflows by workflow and PR number; other events use unique run IDs and attempt numbers. Protected dispatch-only workflows and all job-level controls remain unchanged.

## Changed files

- `.github/workflows/ci-findings-regressions.yml`
- `.github/workflows/ci-security-codeql.yml`
- `.github/workflows/ci-security-osv.yml`
- `.github/workflows/ci-security-scorecard.yml`
- `.github/workflows/ci-security-secrets.yml`
- `.github/workflows/ci-security-workflow-lint.yml`
- `.github/workflows/common-runtime-concurrency.yml`
- `.github/workflows/lint.yml`
- `.github/workflows/protocol-contract.yml`
- `.github/workflows/quick-framework-check.yml`
- `.github/workflows/sonar-native-security.yml`
- `.github/workflows/sonarqube.yml`
- `.github/workflows/test-apache.yml`
- `.github/workflows/test-common.yml`
- `.github/workflows/test-connectors-with-crs-no-mrts.yml`
- `.github/workflows/test-envoy.yml`
- `.github/workflows/test-haproxy.yml`
- `.github/workflows/test-lighttpd.yml`
- `.github/workflows/test-nginx-exact-head.yml`
- `.github/workflows/test-nginx.yml`
- `.github/workflows/test-traefik.yml`
- `.github/workflows/validate-go-candidate.yml`
- `.github/workflows/verified-report-governance.yml`
- This Change Record and its German companion

## Commands executed

- Checksum-verified actionlint 1.7.12: `actionlint -color=false -shellcheck='' -pyflakes='' <23 affected workflow files>`: exit 0.
- Python/PyYAML baseline comparison: all 23 changed workflows parsed; only top-level concurrency and the five push filters differ. Non-PR workflow files are byte-identical.
- Pinned Framework `check-github-actions-workflows.py --workflow-root <workflow root>`: both baseline and candidate yielded the same 122 normalized diagnostics; no new diagnostic.

## Security impact

No permissions, action pins, checkout settings, steps, required job identities or protected workflow definitions changed.

## Runtime evidence

No runtime evidence was collected or claimed. This is GitHub Actions scheduling only.

## Known limitations

Concurrency keeps the newest run per workflow and PR, not one workflow for an entire PR. GitHub does not guarantee execution order within a concurrency group.

## Remaining risks

GitHub-hosted runs must confirm the new scheduling behavior. The baseline checker findings are not fixed here.

## Checks not run and rationale

No live test push was made to observe cancellation. ShellCheck and Pyflakes were omitted from the focused YAML/expression lint; executable steps are unchanged.

## Final diff and review status

Static checks completed. Hosted validation and human review remain pending.
