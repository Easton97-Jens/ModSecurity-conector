# Change Record: CR-20261203-nginx-phase4-doc-contract

**Language:** English | [Deutsch](CR-20261203-nginx-phase4-doc-contract.de.md)


## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-nginx-phase4-doc-contract |
| Date (UTC) | 2026-12-03 |
| Base revision | `f823be9541d053afcb82980caba2ecdd8ab89de7` |

## Motivation and problem statement

The guide described MIME scope as a connector decision and presented an archived fixture failure in the current tense.

## Acceptance criteria

Both guides describe engine-owned MIME selection and the unsupported pre-commit capability. Historical observations retain their revisions.

## Implementation decision and rationale

The guides name the engine MIME and limit directives, describe when the body filter decides P4, and date the archived fixture failure.

## Changed files

Updated `docs/connectors/nginx.md` and `docs/connectors/nginx.de.md`. This paired Change Record accompanies the edit.

## Commands executed

`rtk make check-bilingual-docs check-doc-links` and `rtk bypass git diff --check` passed on Parent `f823be95` with Framework `1b8a0905`.

## Security impact

The documentation clarifies how administrators interpret P4 configuration and evidence.

## Runtime evidence

Both guides describe the same contract. The cited host observations retain their original source revisions.

## Known limitations

NGINX declares `phase4_pre_commit_deny` as `not_implemented` in the current body-filter path.

## Remaining risks

A future pre-commit body decision needs its own product contract and native evidence.

## Checks not run and rationale

Runtime qualification belongs to the revision-bound NGINX runs. The documentation checks exercise the changed guides.

## Final diff and review status

The documentation diff was reviewed and checked for whitespace. GitHub evaluates the draft pull-request head.
