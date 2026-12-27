# Change Record: CR-20261227-remove-command-integrations

**Language:** English | [Deutsch](CR-20261227-remove-command-integrations.de.md)

Removal of the requested command integrations.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261227-remove-command-integrations |
| Date (UTC) | 2026-12-27 |
| Base revision | `e35695dd826a294123a4d02a0d98241082f6f26a` |

## Motivation and problem statement

The owner requested removal of RTK and Sonar from Parent and the local Codex setup.

## Acceptance criteria

Commands run directly; active hooks, workflows, scanner dependencies and policy requirements are removed. Parent validation passes; unrelated work and repository boundaries are preserved.

## Implementation decision and rationale

Remove the integration rather than retaining inactive wrappers. Keep historical evidence and pinned Framework parser compatibility. Local installations and hooks were also removed; those host changes are not part of this commit.

## Changed files

Updated `.codex/` policies, hooks, validators and manifests; removed scanner workflows, configuration and dependencies; updated workflow updaters and EN/DE README, handoff and security-tooling documentation. Historical links now point to the retained Git revision.

## Commands executed

Passed: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 tests), and `git diff --check`. Workflow lock/coverage and ordinary action update checks passed offline using `.venv/bin/python`.

Passed: `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 check-bilingual-docs check-doc-links` (bilingual documentation, repository paths and links). Configuration and shell syntax checks passed.

## Security impact

Sonar scanning and its Quality Gate are intentionally removed at the owner’s request. Independent scanners, authentication, runtime isolation and Git protections are retained. No credentials were published.

## Runtime evidence

Not applicable: connector product code and runtime behavior are unchanged.

## Known limitations

Historical reports and the pinned Framework parser compatibility reference remain. Framework and MRTS are unchanged by this task. Remote branch protection, remote services and stored service credentials were not changed.

## Remaining risks

A server-required check associated with a removed workflow may require a separate repository-settings change before merge. No merge is authorized.

## Checks not run and rationale

Full connector runtime tests and hosted CI were not run for this configuration removal. No runtime or current-head hosted acceptance is claimed.

## Final diff and review status

The scoped diff was reviewed. Delivery is restricted to a task branch; the pre-existing Framework gitlink change and unrelated local files are excluded.

Conflict resolution integrates `216f0138` (RTK removal from `master`), retains the expanded direct-command authorization policy and removes the remaining Sonar requirements. Parent policy digests are regenerated.
