# Project Common route documentation with the Framework update

**Language:** English | [Deutsch](CR-20261222-atomic-native-route-docs.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-atomic-native-route-docs |
| Date (UTC) | 2026-12-22 |
| Base revision | 4c01e42ea85f2464a2d9ad9618889b241697bee9 |

## Motivation and problem statement

Update submodules run 51130524405 rejected Framework 68ff91f6 because Parent Common design tables still select six routes. Framework 412e200b requires those six rows; the new Framework requires four. A documentation-only prerequisite also fails the old contract, so the two tables must change with the Framework pointer.

## Acceptance criteria

Validate and publish the same four-route tables with the pointer; derive changes from committed Parent bytes; preserve unrelated prose, all Git-state and read-only-source checks, the three-file candidate artifact contract, and the unchanged MRTS selection.

## Implementation decision

The trusted Parent projection tool admits exactly the native four-row map or its exact six-row predecessor and removes only the two retired rows. It accepts only the committed or exact projected destination bytes, rejects unsafe files, and checks destinations during atomic replacement. The workflow applies this data after exact Git-state and pin checks and before its immutable source snapshot. The publisher independently derives the same data from its reviewed Parent commit. Only the two fixed Common design paths join its explicit publication list.

## Changed files and tests

Parent projection tool; Update submodules workflow; quick-check workflow; dedicated Parent unit tests. No Framework or MRTS source, revision pin or gitlink changes are included.

## Commands and results

Twelve new functional regressions passed: exact content preservation, idempotence, a native baseline, unrelated edits, invalid or duplicate route maps, symlink files and ancestors, hardlinks, executable files, invalid revisions, size bounds and rejection of Common documents in candidate artifacts. Critical Ruff checks passed. All 43 existing document-projection, candidate-state and local updater regressions passed. The projected real EN/DE Parent inputs also pass the official Framework68 common-design contract. Hosted current-head checks are recorded in the PR evidence.

## Security impact

Candidate artifacts still admit only the original three paths. Common tables come from fixed Parent Git blobs, not candidate code or candidate-supplied documents. Head, hooks, index, lineage, nested metadata, immutable namespace and source inventory enforcement remain unchanged. The projection precedes the snapshot and is then read-only during candidate execution.

## Documentation and runtime evidence

This paired record describes the adoption boundary. The C/C++ cleanup and latest-library runtime evidence remain in dependent Parent PR #585.

## Checks not run

The corrected hosted Update submodules run requires this prerequisite on master. No new connector runtime campaign is claimed by this infrastructure change.

## Limitations and residual risk

The new prerequisite needs its own explicit master-integration authorization. After it merges, rerun the prescribed workflow, verify the generated pointer/document diff and current-head gates, then update and qualify #585.

## Final diff and review status

Focused Parent-only prerequisite; original checkout and MRTS preserved. Review the exact projection inputs, fixed path sets and both workflow call sites before integration.
