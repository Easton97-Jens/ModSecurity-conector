# Change Record: CR-20261212-submodule-document-projection

**Language:** English | [Deutsch](CR-20261212-submodule-document-projection.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-submodule-document-projection |
| Date (UTC) | 2026-12-12 |
| Base revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation and acceptance criteria

The official `Update submodules` validator rejected Framework master `791b980f3a8c2296565fdfc0c78d8da141be493a`: its source-backed renderer changes the two Apache configuration references and the configuration inventory. Parent master still pins Framework `b24dbe7981f9e067e9f1445f165ff5819668b7da`, whose renderer expects the old bytes. A separate documentation PR or a gitlink-only update would fail one of these checks. The pin and the three generated files need one verified publication.

The existing read-only validation must still check all Parent and Framework sources. Candidate code may run only as the unprivileged validator without the publisher token. The publisher may copy only the three registered generated documents as checked data, with exact Parent, candidate and workflow-run identity. The resulting pin PR must pass the normal generator and CI checks without projection mode.

## Implementation decision

The Parent generator retains its ordinary behavior by default. In the exact `/source` and `/external` validator namespace it can check all 21 registered renderer outputs, compare the 18 unaffected outputs with immutable Parent files, and place the three changed outputs under a fresh external directory. The Framework checker and `connector.mk` use that explicit projection only in the same namespace; those Framework changes are delivered separately.

After the candidate namespace exits and the existing source-inventory verification succeeds, a trusted Parent helper seals the three files and a manifest containing sizes, SHA256 hashes, Parent SHA, candidate SHA and run attempt. The validator uploads that fixed tree. The publisher downloads it from the same workflow run, validates its structure and identity again, and copies the admitted bytes without importing Framework candidate code. The workflow's staged-path and raw-mode allowlists include exactly these three additional regular files alongside the existing gitlink and component-pin paths.

## Changed files

- `.github/workflows/update-submodules.yml`
- `ci/tools/generate-connector-config-reference.py`
- `ci/tools/submodule-document-projection.py`
- This Change Record and its German companion

## Validation and evidence

The old pinned Framework renderer and checker still pass on the Parent preparation tree: 21 generated files current and source-backed reference checks PASS. Focused local tests passed: 6 Framework checker projection tests, 9 Parent generator projection tests, 14 artifact seal/apply tests, 13 existing local updater Git tests and one new projected-document path/mode guard test. The mode guard requires 100644 modifications for these three documents. The workflow YAML checker passed; all 27 embedded Bash steps passed `bash -n`; `git diff --check` passed. A read-only security review found no validated trust-boundary defect.

The earlier official updater run `48969915323` failed at the three stale generated files before publication. This preparation change has not yet been exercised in the GitHub-hosted private namespace. Framework projection support, official updater rerun, resulting pin PR CI and SonarQubeCloud zero-new-issue gate remain required.

## Security impact and limits

The token-bearing publisher receives only bounded UTF8/JSON document blobs from the completed tokenless validation. Symlinks, hardlinks, executable files, extra paths, duplicate entries, excessive sizes and mismatched hashes or identities are rejected. No connector runtime behavior changes in this Parent preparation PR. The real artifact handoff and staged pin/document tree require the official workflow for final evidence.

## Final diff and review status

The preparation diff and targeted tests have been reviewed locally. PR CI, Cloud quality gate and master integration are pending.
