# Change Record: CR-20261203-report-retention-context

**Language:** English | [Deutsch](CR-20261203-report-retention-context.de.md)


## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-report-retention-context |
| Date (UTC) | 2026-12-03 |
| Base revision | `45a475c09657c8d25745654b9d435843767cc555` |

## Motivation and problem statement

The local report rules belong in versioned agent context. A fresh checkout needs a stable source for the per-PR limit and the seven-day archiving rule.

## Acceptance criteria

- Route report work to the canonical policy through the context index and `AGENTS.md`.
- Update one active local report per PR. Allow at most one versioned EN/DE Change Record per PR.
- Archive after more than seven days since the last change and preserve access to the report. Keep paths used by active checks.

## Implementation decision and rationale

Use the documentation and traceability policy already owned by the Parent. Reuse its policy text from Parent #491 so the digest matches Framework #225. Align the public EN/DE instructions with the last-change rule. Refresh the catalog digest for the current SonarQube policy because the same Framework revision pins it.

## Changed files

- `.codex/context/documentation-and-traceability.md`
- `.codex/context/index.md`
- `.codex/inheritance-manifest.toml`
- `AGENTS.md`
- `docs/change-traceability.md`
- `docs/change-traceability.de.md`
- `reports/README.md`
- `reports/README.de.md`
- `reports/audits/change-records/CR-20261203-report-retention-context.md`
- `reports/audits/change-records/CR-20261203-report-retention-context.de.md`

## Commands executed

- `rtk bypass python3 .codex/bin/validate-codex-inheritance.py --check --repository parent --json` passed.
- `rtk bypass python3 .codex/bin/validate-codex-inheritance.py --check --repository framework --json` passed with Framework `3d7ac066`. It reported the two expected digest mismatches with the current gitlink `865c3bee`.
- `rtk bypass make -j2 PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 check-bilingual-docs check-doc-links` passed with `FRAMEWORK_ROOT` set to the pinned checkout and `PYTHONDONTWRITEBYTECODE=1`.
- `rtk bypass python3 -P ci/tools/new-change-record.py check` passed with the pinned Framework Python context.
- `rtk bypass git diff --check` passed.

## Security impact

The change sets the retention policy for sanitized reports. The SonarQube policy source and CI security workflows retain their existing content.

## Runtime evidence

Runtime evidence is outside the scope of this agent instruction and documentation change.

## Known limitations

The rule relies on agents applying it during report work. The patch contains no archive operation or CI retention enforcement.

## Remaining risks

Parent #493 carries the Framework gitlink and workflow pins needed for inherited-policy digest validation on `master`. Parent #491 also includes these policy paragraphs and separately handles generated reports.

## Checks not run and rationale

Connector builds and runtime tests were inapplicable to the changed files. The user waived the local Sonar Secrets scan for this report policy task.

## Final diff and review status

The changes are scoped to agent instructions, catalog digests, the EN/DE reader documentation and this EN/DE Change Record. The branch is intended for Draft PR review.
