# Change Record: CR-20261227-remove-command-integrations

**Language:** English | [Deutsch](CR-20261227-remove-command-integrations.de.md)

Removal of the requested command integrations.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261227-remove-command-integrations |
| Date (UTC) | 2026-12-27 |
| Base revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation and problem statement

The owner requested removal of RTK and Sonar from Parent and the local Codex setup.

## Acceptance criteria

Commands run directly; active hooks, workflows, scanner dependencies and policy requirements are removed. Parent validation passes; unrelated work and repository boundaries are preserved.

## Implementation decision and rationale

Remove the integration rather than retaining inactive wrappers. Keep historical evidence and pinned Framework parser compatibility. Local installations and hooks were also removed; those host changes are not part of this commit.

## Changed files

Updated `.codex/` policies, hooks, validators and manifests; removed scanner workflows, configuration and dependencies; updated workflow updaters and EN/DE README, handoff and security-tooling documentation. Historical links now point to the retained Git revision.

## Commands executed

Passed: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 tests), and `git diff --check`. Workflow lock/coverage and ordinary action update checks passed offline using `/root/git/ModSecurity-conector/.venv/bin/python`.

Passed: direct execution of `check-bilingual-docs.py`, `check-repository-path-references.py` and `check-doc-links.py` from exact pinned Framework `6e59c96982bc70762449f26f5a32d9731c0d2843`, exported locally for validation. Python, TOML and hook JSON syntax passed. No toolchain or dependency installation.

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

Branch scope: `ModSecurity-conectoren`. Preserve the existing Go updater, Go Dependabot inventory and six-connector policy data. No product source or Framework gitlink changes.

Integrated concurrent RTK-only base update `a8f490b7` (#625); preserved its expanded command policy and historical command corrections. Sonar removal remains in this PR.
