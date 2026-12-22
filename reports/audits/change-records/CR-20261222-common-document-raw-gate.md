# Admit verified Common documents in the publisher raw-diff guard

**Language:** English | [Deutsch](CR-20261222-common-document-raw-gate.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-common-document-raw-gate |
| Date (UTC) | 2026-12-22 |
| Base revision | c810a67d05f8a0a1894a819f1faa93f2cf5ca4c7 |

## Motivation and problem statement

Update submodules run 51159273416 passed the complete isolated read-only validation, source inventory, Common-document restoration and final strict Git-state checks. The publisher then stopped before publication: its separate raw-diff guard did not yet admit the six Common documents already registered for trusted derivation, named-path admission and staging.

## Acceptance criteria

Admit precisely those six documents as existing mode 100644 modifications in the actual publisher raw-diff guard. Preserve the exactly-one Framework gitlink requirement and every unknown-path, mode and status rejection. Verify staged and historical Git output and the complete captured failed transition.

## Implementation decision and rationale

Add six literal paths to the existing strict document branch of require_expected_update_raw. The unchanged branch requires old/new mode100644 and status M. No directory prefix, wildcard, permissive fallback or candidate artifact expansion is added. Update the generated maintenance PR description to name the independently derived Common documents.

Parent regressions extract and execute the actual reviewed workflow function from a private script file. Positive cases include all registered documents, component-pin paths and real staged/committed Git output; negative cases exercise unknown/self-modifying paths, executable/symlink/mode changes, add/delete/type/rename statuses and missing/duplicate/foreign gitlinks.

## Changed files

Update submodules workflow, the existing Parent Common-document regression script and this single paired Change Record. No product C/C++ source, helper derivation, Framework/MRTS source, gitlink, dependency lock or revision pin changes.

## Commands executed

RTK-wrapped Parent regression script: 26 tests passed, including seven new publisher methods. Fourteen existing Framework local-Git/publisher identity/history tests passed. The original workflow failed the new valid-transition regressions as expected (eight failed assertions across seven methods/subtests); existing rejection checks passed.

A replay of all 28 actual raw records captured from run51159273416 passed the corrected actual function. External publisher-raw-captured-replay.json records the exact workflow SHA-256 and source revisions. actionlint and critical Ruff checks passed; final bilingual, SPDX, formatting and diff checks are required before publication.

## Security impact

Exactly-one gitlink, exact gitlink transition checks, strict regular-document modes/status, closed named paths, primary-pin verification, sealed three-file artifacts, source isolation, PR/App identity, commit lineage and freshness checks remain enforced. The new path entries align this last gate with already reviewed trusted document derivation.

## Runtime evidence

The actual publisher gate accepted the complete captured transition and real staged/committed fixture records. This is control-plane evidence. The official isolated read-only validation already passed on master c810a67d before this narrowly scoped publisher correction.

## Known limitations

The protected publisher must execute through Update submodules after integration. Local execution of its actual gate does not replace the hosted publication, associated PR checks or final Parent/Framework runtime-pair verification.

## Remaining risks

Required current-head CI and Quality Gates remain merge prerequisites. Parent #585 still needs the dedicated submodule-update PR to merge first and must inherit its gitlink and pins through an ordinary base merge.

## Checks not run and rationale

Local full native runtime/quick-check groups were not repeated for this raw-diff-only change; their underlying code is unchanged and previous local checks passed. Current-head hosted quick-check and native CI remain mandatory. No new dependency or protocol campaign is included.

## Final diff and review status

The narrowly scoped workflow/test diff is reviewed in the existing isolated task worktree on a new branch. The current user grant covers necessary Parent bootstrap corrections in this C/C++ cleanup scope. Integration remains conditional on all mandatory current-head checks.
