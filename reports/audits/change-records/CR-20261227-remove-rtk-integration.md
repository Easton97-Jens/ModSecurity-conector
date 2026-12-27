# CR-20261227-remove-rtk-integration

**Language:** English | [Deutsch](CR-20261227-remove-rtk-integration.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261227-remove-rtk-integration |
| Date (UTC) | 2026-12-27 |
| Base revision | 10aa688637ee15303e01e1c5cb53b003a8a153b2 |

## Motivation and problem statement

Remove the mandatory local command proxy at the user's request.

## Acceptance criteria

No active wrapper requirement or command dependency in the changed files; repository boundaries preserved.

## Implementation decision and rationale

Execute native commands directly and remove the command hook, mandatory wrapper rules and wrapper dependency in the inheritance updater. Preserve independent authentication and secret-scanning policies. Deliver Framework separately without a gitlink change.

## Changed files

`AGENTS.md`, `.gitignore`, `.codex/`, `docs/sonarqube-analysis.md`, `docs/sonarqube-analysis.de.md`.

## Commands executed

Earlier development checks: Python syntax, diff hygiene and Parent structural validation passed; 22 focused Framework tests passed in the original worktree. No checks rerun for this upload.

## Security impact

The user explicitly authorized upload without checks after the SSH Secrets scanner was unavailable (exit 255). Local commit/push hooks are skipped only for these delivery commands; persistent security and CI configuration is unchanged.

## Runtime evidence

No new host execution or exact-commit runtime acceptance.

## Known limitations

MRTS remains read-only. Historical capture objects and prior reports are retained. Framework structural validation is blocked by absent local configuration; Parent inheritance validation reports an unrelated existing Phase-4 digest mismatch.

## Remaining risks

Delivery is unverified; no merge or integrated Parent/Framework acceptance is claimed.

## Checks not run and rationale

No new Secrets scan, tests, build, lint or CI/Quality-Gate verification for this upload, following the explicit current user instruction.

## Final diff and review status

Task-owned changes isolated in a separate delivery worktree. Existing unrelated changes remain in the original checkout. Upload targets a new task branch; no merge is authorized.

