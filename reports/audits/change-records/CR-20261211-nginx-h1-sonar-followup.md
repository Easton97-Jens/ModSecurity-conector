# Change Record

**Language:** English | [Deutsch](CR-20261211-nginx-h1-sonar-followup.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-nginx-h1-sonar-followup |
| Date (UTC) | 2026-12-11 |
| Base revision | `97020285` |

## Motivation and problem statement

SonarCloud reported C:S5955 for a loop variable and C:S995 for a read-only request parameter in Parent PR #520.

## Acceptance criteria

Declare the loop cursor where it is used and qualify the read-only request pointer. Verify the same NGINX structure and native behavior.

## Implementation decision and rationale

Limit the request-chain cursor to its loop and qualify the input of the bounded response-chain predicate as const.

## Changed files

The NGINX request-body access source and response-body filter source contain the two declaration changes.

## Commands executed

The local NGINX Common adoption checker accepted the follow-up with the updated Framework checker.

## Security impact

The declarations preserve request body processing, the first-chain bound and the streaming path.

## Runtime evidence

The pinned H1 workflow supplies the runtime evidence after integration.

## Known limitations

Phase 1 drop remains a deny on the pinned engine.

## Remaining risks

Hosted SonarCloud and the final pinned H1 run validate the integrated revision.

## Checks not run and rationale

Official H1 acceptance follows the merge of this Parent pull request.

## Final diff and review status

The Parent inherits the Framework checker update from the dedicated gitlink PR.
