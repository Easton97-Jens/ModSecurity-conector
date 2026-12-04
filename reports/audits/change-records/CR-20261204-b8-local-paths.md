# Change Record: CR-20261204-b8-local-paths

**Language:** English | [Deutsch](CR-20261204-b8-local-paths.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261204-b8-local-paths |
| Date (UTC) | 2026-12-04 |
| Base revision | `017ba7ff6c94a99f6de7ee336976613bd44bda01` |

## Motivation and problem statement

Review item B8 (rest): `AGENTS.md` and the versioned `.codex/` policies still
named machine paths of one workstation, such as the Parent checkout under
`/root/git/` and a skill file under `/root/.agents/`. They are harmless but
reveal the working environment, and they are wrong on any other machine.

## Acceptance criteria

- `AGENTS.md`, `.codex/context/` and `.codex/bin/` name no absolute
  workstation path. They refer to the variables that the local, unversioned
  `.codex/config.toml` exports (`CONNECTOR_ROOT`, `CODEX_PROJECT_STATE`,
  `CODEX_RUN_ROOT`) or to a home-relative path (`~/.agents/...`).
- The AI handoff (EN/DE) names its raw result directory relative to
  `CODEX_RUN_ROOT`.
- `validate-v32-structure.py` still requires the skill reference in
  `AGENTS.md` and `task-workflow.md`, and still rejects the legacy runtime
  root, now below any parent directory.
- The Parent inheritance catalog and the Framework and MRTS templates carry the
  digests of the changed policies; `validate-codex-inheritance.py --check
  --repository parent` passes.

## Implementation decision and rationale

- The variables already exist in the local `.codex/config.toml`; the policies
  now name the variable instead of its value, so the text stays correct when
  the checkout or task root moves.
- `~/.agents/...` resolves to the same file for the current user and does not
  name the account.
- The legacy check matched the old runtime root below one fixed checkout
  parent only. It now matches a `.codex-runtime` directory below any parent;
  no versioned file contains such a path. The literal stays split so the
  validator does not match itself.
- Digests were refreshed with `.codex/bin/update-codex-inheritance.py`
  (dry run, then `--write`) after a gitleaks scan of the selected files, as the
  updater requires. This also fixes the stale `PARENT-FRAMEWORK-ORCHESTRATION`
  digest that `master` already had.
- Not changed: `docs/testing-and-evidence.md` (EN/DE) and `NATIVE_CI_ROOT` in
  `sonar-native-security.yml` name `/var/tmp/codex/ModSecurity-conector`
  because Framework harnesses and the native Sonar build require that root in
  code; the text describes an enforced contract. Historical evidence under
  `reports/audits/` and `reports/testing/` and earlier Change Records keep the
  paths they recorded.

## Changed files

- `AGENTS.md`
- `.codex/bin/validate-v32-structure.py`
- `.codex/context/framework-orchestration.md`
- `.codex/context/resources-and-storage.md`
- `.codex/context/security-runtime-preflight.md`
- `.codex/context/task-workflow.md`
- `.codex/inheritance-manifest.toml`
- `.codex/inheritance-templates/framework-inheritance-manifest.toml`
- `.codex/inheritance-templates/mrts-inheritance-manifest.toml`
- `docs/AI-HANDOFF.md`
- `docs/AI-HANDOFF.de.md`
- `reports/audits/change-records/CR-20261204-b8-local-paths.md`
- `reports/audits/change-records/CR-20261204-b8-local-paths.de.md`

## Commands executed

- `.venv/bin/python -P .codex/bin/validate-codex-inheritance.py --check
  --repository parent`: pass (it reported the stale
  `PARENT-FRAMEWORK-ORCHESTRATION` digest on the base revision). With `--all`
  the Framework manifest reports the three old Parent digests and the MRTS
  manifest is missing (see Known limitations).
- `.venv/bin/python -P .codex/bin/validate-v32-structure.py`: pass. A probe
  file containing a `.codex-runtime` path below another parent was rejected,
  then removed.
- `python -m unittest test_update_codex_inheritance` in `.codex/tests`:
  22 tests pass.
- `make check-bilingual-docs check-doc-links check-repository-architecture
  check-ci-security-contract check-runtime-path-policy`: pass.
- `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check`,
  `git diff --check`: pass.
- gitleaks on every changed file before the digest update and on the staged
  diff: no leaks.

## Security impact

Less disclosure of the local environment in versioned files. No change to
product code, CI permissions or security checks.

## Runtime evidence

None; documentation, policy and local validator change.

## Known limitations

- The Framework's own `.codex/inheritance-manifest.toml` still pins the old
  Parent digests of the three inherited policies (one was already stale on
  `master`); it is refreshed in a separate Framework pull request.
- The MRTS inheritance manifest is missing; that predates this change and
  needs MRTS work, which requires an explicit MRTS selection.

## Remaining risks

A tool that read the literal paths from these policies would now read
variable names; no versioned tool does.

## Checks not run and rationale

- No workflow runs the inheritance validators; they ran locally.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.
