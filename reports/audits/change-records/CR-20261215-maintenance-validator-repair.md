# Change Record: CR-20261215-maintenance-validator-repair

**Language:** English | [Deutsch](CR-20261215-maintenance-validator-repair.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261215-maintenance-validator-repair |
| Date (UTC) | 2026-12-15 |
| Base revision | `b024f212607ca06107dbcb6b40c1054431d9f939` |

## Motivation and problem statement

Tool updater run [49431001282](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/49431001282) resolved Sonar v8.5.1 although the frozen private diagnostic contract admits exactly v8.4.1. Initial PR CI also rejected the Change Record structure.

## Acceptance criteria

Exclude only frozen Sonar from automatic candidates; reject drift in its reviewed lock identity and explicit updates. Preserve eligibility of other Action/tool updates and all security checks. Both Change Records must satisfy the bilingual documentation contract.

## Implementation decision and rationale

Enforce the existing frozen identity in resolver and candidate-shape validation rather than changing the approved version or bypassing the private role check. Add a focused regression test and restore the canonical bilingual record headings and identity fields.

## Changed files

`ci/tools/update-workflow-tools.py`, `ci/tools/test-frozen-sonar-updater.py`, bilingual `docs/security/ci-security-tooling` documentation, and this paired Change Record.

## Commands executed

Isolated source probe: original candidate rejected; removing only the prohibited Sonar record permitted application of the remaining exact candidate to 13 files in a private test tree. Four focused unit tests and Python syntax compilation passed. The follow-up checks both records with the existing bilingual validator.

## Security impact

No permissions, validation, Sonar pin or Quality Gate relaxed. No MRTS or gitlink update. No maintenance update is published by this PR.

## Runtime evidence

The exact captured candidate replay and focused tests provide evidence for candidate validation, not a full native runtime acceptance result.

## Known limitations

Native CI must verify the whole change. The Lighttpd stock sidecar Sonar parity failure was also observed on master independently of this PR and is separate from the maintenance repair.

## Remaining risks

After reviewed Framework integration, the normal submodule maintenance path must carry its pin before the original maintenance workflows can be rerun on master. The existing Lighttpd parity issue needs independent review.

## Checks not run and rationale

The operator's RTK/project environment and full native CI were unavailable in the isolated scratch tree.

## Final diff and review status

The follow-up corrects the bilingual lint failures only. Draft PR [#570](https://github.com/Easton97-Jens/ModSecurity-conector/pull/570) remains open, unmerged, for CI and review.
