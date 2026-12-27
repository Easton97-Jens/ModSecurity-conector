# Change Record: CR-20261227-remove-command-integrations

**Language:** English | [Deutsch](CR-20261227-remove-command-integrations.de.md)

Removal of the requested command integrations.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261227-remove-command-integrations |
| Date (UTC) | 2026-12-27 |
| Base revision | `fc1fe1e27729d2a60496c42d3ed97a11ef0ec9ab` |

## Motivation and problem statement

The owner requested the RTK and Sonar removal on `rust` as well. This ports only the requested integration changes onto that branch.

## Acceptance criteria

Commands run directly; active hooks, workflows, scanner dependencies and policy requirements are removed. Rust/Go source, existing workflow inventory, gomod Dependabot entries and Git pins remain unchanged.

## Implementation decision and rationale

Port the bounded removal without merging unrelated master changes. Keep the rust branch’s handoff, connector coverage and workflow inventory. Preserve historical evidence and pinned Framework parser compatibility. Local tools were already uninstalled in the preceding task.

## Changed files

Updated `.codex/` policies, hooks, validators and manifests; removed scanner workflows, configuration and dependencies; updated workflow updaters and EN/DE README, handoff and security-tooling documentation. Historical artifact links point to the retained rust baseline Git revision.

## Commands executed

Passed: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 tests) and `git diff --cached --check`. Offline updater lock/coverage, ordinary action update, preserved gomod Dependabot and YAML/TOML/JSON/Python syntax checks passed with the existing validation interpreter.

The pinned documentation checkers `check-bilingual-docs.py`, `check-repository-path-references.py` and `check-doc-links.py` passed with explicit `CONNECTOR_ROOT`, `CONNECTOR_REVISION`, `TEST_ROOT` and `PYTHONPATH`.

## Security impact

Sonar scanning and its Quality Gate are intentionally removed at the owner’s request. Independent scanners, authentication, runtime isolation and Git protections are retained. No credentials were published.

## Runtime evidence

Not applicable: connector product code and runtime behavior are unchanged.

## Known limitations

Pinned Framework `42f34b33aeec5751ebc6829edf23996f11f3d23f` was exported from the existing local object store for documentation checks; no Framework/MRTS source or gitlink was changed. Historical records and parser compatibility references remain. Remote settings, services and stored credentials were not changed.

## Remaining risks

A server-required check associated with a removed workflow may require a separate repository-settings change before merge. No merge is authorized.

## Checks not run and rationale

Full connector runtime tests and hosted CI were not run for this configuration removal. No runtime or current-head hosted acceptance is claimed. No dependencies were installed.

## Final diff and review status

The scoped diff was reviewed against the rust baseline. Delivery is restricted to a task branch targeting `rust`; no unrelated source, Framework gitlink or other local files are included.
