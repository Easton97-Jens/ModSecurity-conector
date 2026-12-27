# Request-body hold policy

**Language:** English | [Deutsch](request-body-hold-policy.de.md)

Adopted 2026-12-14 for the earlier C/Go routes and retained as a Rust migration
target. This is a requirement, not a current Rust runtime result. The Rust crate
guides and source describe implemented behavior; complete profile acceptance
remains 0/10. The reference mechanisms below do not prove Rust parity.

## Requirement

- In every selected route profile that can produce a disruptive request
  result (blocking profiles: <code>safe</code>, <code>strict</code>,
  <code>all</code> with <code>SecRuleEngine On</code>), the connector must
  not release request-body bytes to the upstream before the Common Phase 2
  verdict is complete. For a Phase 2 deny, the upstream receives zero body
  bytes.
- Incremental sending stays permitted only for the P4 response-body path
  after response commitment, per the
  [Rust lifecycle overview](../architecture.md#connector-neutral-core). Request phases
  P1--P3 wait for their verdict.
- <code>off</code> and <code>DetectionOnly</code> enforce no verdicts; the
  hold is not required there and streaming modes remain available for those
  non-blocking deployments.
- A hold mode is not a prefix inspection. Offered, retained, and proven
  inspected bytes are different facts; incomplete, limited, or failed input
  fails closed instead of forwarding a prefix.

## Reference mechanisms and current Rust gaps

| Route | Earlier C/Go mechanism or target | Rust source and remaining proof |
| --- | --- | --- |
| [NGINX native](../../modsecurity-connectors/nginx/README.md#ownership-and-phase-handling) | Access phase held the body before upstream dispatch. | Rust reads the body before P2 completion; full fixed/chunked receipt, faults and profile acceptance remain to prove. |
| [lighttpd Stock sidecar](../../modsecurity-connectors/lighttpd/README.md) | Private spool with replay after P2 allow. | Rust has a private spool; complete hold/fault and client-visible acceptance remain to prove. |
| [lighttpd patched](../../modsecurity-connectors/lighttpd/README.md#native-patched-plugin) | Host request queue retained until P2. | Rust maps borrowed body ranges; complete pre-upstream hold and fault evidence remain to prove. |
| [HAProxy HTX](../../modsecurity-connectors/haproxy/README.md#native-direct-htx-engine) | Blocking example bundles selected `http-buffer-request` and buffered mode. | The current Rust direct route does not promise request withholding; port the gate and verify it. |
| [Envoy ext_proc](../../modsecurity-connectors/engvoyext_proc/README.md) | Blocking templates selected buffered request mode. | Rust accepts selected buffered mode; complete hold and chunked-body host acceptance remain to prove. |
| [Traefik native UDS](../../modsecurity-connectors/traefik/README.md#asynchronous-product-service) | Go middleware selected private `requestHoldDirectory`. | Rust service work does not establish a host middleware hold; port and verify the host route. |
| [Apache native](../../modsecurity-connectors/apache/README.md#directives-and-lifecycle) | Earlier pre-forward gate design. | Rust uses private APR spool/replay; GETLINE, filter modes and complete host acceptance remain open. |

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

- Each Rust route selects and tests its blocking-profile gate in its own change;
  reusable Framework cases are updated in the Framework first. The full
  evidence matrix above applies to every route, including NGINX and lighttpd.
- After a Rust route satisfies this target, update its crate guide, capability
  declaration and [Rust architecture](../architecture.md#behavior-preservation)
  with exact source-bound evidence. Until then, retain the gap rather than an
  accepted-state claim.
