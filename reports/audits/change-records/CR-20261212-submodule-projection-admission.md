# Change Record: CR-20261212-submodule-projection-admission

**Language:** English | [Deutsch](CR-20261212-submodule-projection-admission.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-submodule-projection-admission |
| Date (UTC) | 2026-12-12 |
| Base revision | `fcd6874aeab39505df91b6f0d6ada62d02e3e2de` |

## Motivation and problem statement

The official `Update submodules` run `48984384538` passed the candidate quick check but failed when sealing the projected documents: its existing trusted namespace invokes the Parent generator with plain `--check`, leaving `/external/submodule-docs` absent. The newer Parent workflow then correctly rejected the missing three-file handoff. A later pin must use the matching producer and seal contract. PR #541 was subsequently merged from an earlier updater run and does not exercise this new seal.

## Acceptance criteria

Plain `--check` must project exactly the three registered documents only inside the existing unprivileged `/source` and `/external` validator namespace. Ordinary host `--check`, explicit invalid projection requests, stale retained outputs, and the unchanged seal checks must retain their current behavior. The official workflow must create and validate the resulting pin PR.

## Implementation decision and rationale

The Parent generator now uses its existing projection admission predicates both to recognize the exact validator context and to reject explicit requests outside it. In that context, plain `--check` selects `/external/submodule-docs`; the existing `project_outputs` path still checks all 21 renderer outputs and writes only the three registered files. No trusted Framework executable, publisher, document allowlist, or seal validator changes.

## Changed files

- `ci/tools/generate-connector-config-reference.py`
- This Change Record and its German companion

## Commands executed

Pinned Python 3.15.2 compilation passed. Focused admission probes passed one allowed context and seven rejected variants; a generator-entry probe passed implicit projection, ordinary check behavior, and explicit invalid-request rejection. `make check-connector-config-reference`, `make check-bilingual-docs`, `make check-doc-links` and `git diff --check` passed. The first entry probe expected an incorrect rejection exit code; the corrected original-code assertion passed without changing product code.

## Security impact

The implicit path is selected only when the exact existing non-root UID, canonical source and destination, working directory, and validator environment predicates all hold. The original projection and seal validations remain in force. No token-bearing process executes candidate code because of this change.

## Runtime evidence

This changes the updater's document handoff only. It does not change Apache connector runtime behavior; the official updater rerun is the required end-to-end handoff evidence.

## Known limitations

The focused local probes exercise admission and dispatch with a stub renderer. The real private namespace and artifact seal must be exercised by the official workflow after this Parent repair is integrated.

## Remaining risks

The repaired workflow, refreshed pin PR, its current-head CI and SonarQube Cloud Quality Gate remain to be verified.

## Checks not run and rationale

The official hosted updater and pin PR checks require this repair on Parent `master` and cannot run against the unmerged branch.

## Final diff and review status

The focused source diff and local probes have been reviewed. PR checks and master integration are pending.
