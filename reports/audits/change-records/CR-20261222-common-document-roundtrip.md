# Restore verified Common documents during Framework adoption

**Language:** English | [Deutsch](CR-20261222-common-document-roundtrip.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-common-document-roundtrip |
| Date (UTC) | 2026-12-22 |
| Base revision | bf18412cc97e23c3240244293bab08a27fe5de03 |

## Motivation and problem statement

Prescribed Update submodules run 51148209511 stopped without publishing a PR. The native Framework renderer rejected four stale Common configuration documents. The read-only source inventory verified successfully, but the strict final Parent Git-state check rejected the two projected design documents as worktree changes. PR #587 had not covered this complete transition.

## Acceptance criteria

Derive the six exact Common documentation files from committed Parent bytes, validate their native form, and restore their original bytes after immutable-source verification and before the unchanged clean-Parent Git guard. Independently derive the same documents in the publisher. Keep candidate artifact admission at its original three data files, with no executable import or pointer/pin changes in this prerequisite.

## Implementation decision and rationale

Extend trusted Parent derivation with four fixed Common generated documents. Two route tables admit the exact legacy-six or native-four map. Four generated documents admit fixed, count-checked legacy/native prose replacements; all other bytes are preserved. Validate every destination against committed or exact projected bytes before writing. Restoration uses the same admitted bytes and existing no-follow, hardlink, mode, size and race checks.

The immutable read-only inventory is checked before restoration. The original strict Parent/Framework/nested-state validator remains unchanged and receives no dirty-path exemption. Publisher path admission and explicit staging include only the six named Common files. Artifact sealing and admission still accept exactly Apache EN/DE references plus the configuration inventory.

## Changed files

Trusted Parent document helper, the existing Parent regression test, Update submodules workflow and this single EN/DE Change Record. No Framework or MRTS source, gitlink, dependency lock or revision pin is changed.

## Commands executed

RTK-wrapped Parent regression script: 19 tests passed. All 48 existing updater, candidate-state and handoff regressions passed. The full local make quick-check passed with the physically pinned Framework412 checkout. Critical syntax, test formatting and diff checks also passed.

A prospective document-flow probe used actual Parent source and official Framework c8a56db5ead33bf7e00fdef61e46c768286ab8b9 renderer output. It checked all 17 canonical outputs, fixed-six derivation, exact-three seal/admission, independent publisher derivation/application, unchanged strict Parent Git guard and complete restoration in a clean Git fixture. The helper SHA-256 and exact source revisions are retained in external run evidence.

## Security impact

Read-only namespace, immutable source inventory, original Parent/Framework/index/HEAD/hooks/lineage/nested checks, closed artifact path set and bounded data-only publication remain enforced. Unrelated or partially transformed document edits are rejected before writes. No source mutation, unregistered path or candidate code is admitted by the new restoration step.

## Runtime evidence

The prospective document/renderer/artifact/publisher/restoration flow passed with all 17 native outputs matching and original bytes restored. This is control-plane evidence. Connector C/C++ runtime code is unchanged by this PR; prior latest-library compatibility evidence belongs to the cleanup task.

## Known limitations

The protected Linux namespace cannot execute this new workflow revision from an unselected topic ref. Its official master dispatch must be repeated after reviewed integration. The local fixture probe does not replace that hosted execution.

## Remaining risks

Required current-head CI and Sonar gates remain merge prerequisites. Parent cleanup #585 still waits for the dedicated submodule-update PR; it must inherit that PR's pointer and pins through an ordinary base merge.

## Checks not run and rationale

No new native host, CRS, H2/H3 or historical-matrix campaign is required for this documentation-control correction. No dependency upgrade, Framework/MRTS source change or direct submodule publication is performed.

## Final diff and review status

The scoped helper, workflow and test diff was reviewed in an isolated Parent worktree. The paired record and local checks are current. Required current-head hosted checks and a separate integration selection remain mandatory under the Parent master policy; earlier #587 authorization does not expand the selected PR inventory.
