# Request-body hold policy

**Language:** English | [Deutsch](request-body-hold-policy.de.md)

Adopted 2026-12-14. This document states a project requirement, not a runtime
result. Connector guides describe shipped behavior; this policy defines the
required end state and the acceptance evidence that promotes a route to it.

## Requirement

- In every selected route profile that can produce a disruptive request
  result (blocking profiles: <code>safe</code>, <code>strict</code>,
  <code>all</code> with <code>SecRuleEngine On</code>), the connector must
  not release request-body bytes to the upstream before the Common Phase 2
  verdict is complete. For a Phase 2 deny, the upstream receives zero body
  bytes.
- Incremental sending stays permitted only for the P4 response-body path
  after response commitment, per the
  [runtime failure policy](runtime-failure-policy.md). Request phases
  P1--P3 wait for their verdict.
- <code>off</code> and <code>DetectionOnly</code> enforce no verdicts; the
  hold is not required there and streaming modes remain available for those
  non-blocking deployments.
- A hold mode is not a prefix inspection. Offered, retained, and proven
  inspected bytes are different facts; incomplete, limited, or failed input
  fails closed instead of forwarding a prefix.

## Per-route mechanism and current state

| Route | Hold mechanism | Current default | Gap to this policy |
| --- | --- | --- | --- |
| NGINX native | Access phase reads the complete body before upstream dispatch | Already holds, also for HTTP/2 and HTTP/3 | None |
| lighttpd patched | Host retains the request queue until native P2 completes | Already holds | None |
| HAProxy HTX | <code>option http-buffer-request</code> plus <code>request-body-mode buffered</code> | Selected by the blocking example configurations (`safe`, `strict`, `all`); without these settings the body is streamed | None with these settings. A body that does not fit into `tune.bufsize` gets `413` |
| Apache native | Pre-forward verdict gate | Design only, not implemented | Gate implementation and host acceptance required; until then Apache does not satisfy this policy |

The local tests of 2026-12-25 observed the backend directly: with NGINX,
lighttpd, and HAProxy in the setting above, a denied request did not reach it,
neither with a `Content-Length` nor with chunks. With Apache, a denied request
with a chunked body reached it.

## Acceptance evidence per route

A route satisfies this policy only with a current host run that shows all of
the following. Component or source evidence does not substitute.

1. Backend-receipt probe: a Phase 2 deny with a fixed-length body and with a
   chunked body; the recording backend observes zero body bytes and no
   partial body delivery.
2. Keep-alive: a following request on the same connection behaves normally.
3. Fail-closed: hold-capacity exhaustion, spool, timeout, and limit errors
   deny or abort instead of forwarding.
4. P4 unchanged: response streaming follows the existing policy, and the
   run records the actual visible outcomes.
5. Profile scope: the run states the profile; <code>off</code> and
   <code>DetectionOnly</code> runs make no blocking claim.

## Rollout

- Each connector flips its blocking-profile default and adds its acceptance
  evidence in its own change, with the pinned Framework cases involved
  Framework-first. Only Apache is left.
- After a route satisfies the policy, its guide, capability manifest, and
  the [body-inspection review matrix](../body-inspection-review-matrix.md)
  reference this document instead of describing the streaming boundary as
  an accepted state.
