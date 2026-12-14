# Change Record: CR-20261214-request-body-hold-policy

**Language:** English | [Deutsch](CR-20261214-request-body-hold-policy.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-request-body-hold-policy |
| Date (UTC) | 2026-12-14 |
| Base revision | `04527454e6f4f8a67f97cf62b06b8e28490c76a6` |

## Motivation and problem statement

Project decision on 2026-12-14: the upstream must no longer receive request-body bytes before the Phase 2 verdict. Incremental sending is permitted only at P4. Today NGINX and lighttpd hold by default; HAProxy HTX, Envoy ext_proc, and Traefik native hold only through opt-in modes, and Apache's pre-forward gate is design-only. The requirement and its acceptance evidence were not written down anywhere.

## Acceptance criteria

A blocking-capable selected profile holds the request body until the Common P2 verdict; a P2 deny leaves the upstream with zero body bytes, shown by a backend-receipt probe with fixed-length and chunked bodies on a current host run. The policy document states this requirement, the per-route current state, and the acceptance evidence list.

## Implementation decision and rationale

One policy document next to the runtime failure policy instead of per-guide edits: the per-guide current-state statements land separately (draft PR #557), and this document defines the target so per-connector rollout PRs have a fixed reference. No code, default, or check changes in this record.

## Changed files

- `docs/connectors/request-body-hold-policy.md`
- `docs/connectors/request-body-hold-policy.de.md`
- this EN/DE Change Record pair

## Commands executed

- `check-bilingual-docs` (Framework Makefile target): passed.
- Parent CI bilingual check (`connector_suite/.../check-bilingual-docs.py`): `bilingual docs ok`.
- `check-repository-path-references.py` (parent CI copy): `PASS`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: clean.

## Security impact

None in this record. The policy strengthens the protection goal (no upstream body bytes before the P2 verdict) and explicitly forbids prefix forwarding inside hold modes; implementation follows in per-connector changes.

## Runtime evidence

None. The policy states a requirement and evidence requirements; no host run belongs to this change.

## Known limitations

Apache does not satisfy the policy until its pre-forward gate is implemented and host-verified. HAProxy, Envoy, and Traefik satisfy it only in their opt-in modes until their defaults flip. NGINX and lighttpd need only the receipt-probe evidence.

## Remaining risks

Per-connector rollout must keep DetectionOnly and off profiles streamable and must not turn hold capacity into a silent forwarding fallback. The body-inspection review matrix still describes streaming boundaries as current state until each route is promoted.

## Checks not run and rationale

No runtime, framework matrix, or Sonar run belongs to this documentation change; SonarCloud runs on the pull request.

## Final diff and review status

Draft for review. Documentation only; no Framework, MRTS, gitlink, workflow, or source change.
