# Shared transaction and phase contract

**Language:** English | [Deutsch](transaction-phase-contract.de.md)

Status: current Common contract; source-backed adapter boundary

Architecture rationale: [ADR-003](../../docs/decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md)

## Authority and derived P1–P4 meaning

The product selection comprises Apache, NGINX, HAProxy HTX and patched lighttpd.

This contract consolidates the existing neutral phases in
<code>common/include/msconnector/phase.h</code>, the Common engine wrapper,
Common Runtime, native adapter hooks, tests, and the architecture guide. It
does not introduce a new rule-engine phase.

| Business phase | Existing meaning | Completion point |
| --- | --- | --- |
| P1 | Request headers after Connection and URI prerequisites and before request commit. | One request-header decision. |
| P2 | Request-body ingestion. | Exactly one request end-of-stream decision. |
| P3 | Response headers before response commitment while the original status remains mutable. | One response-header decision. |
| P4 | Bounded response-body ingestion. | Exactly one response end-of-stream decision. |

Connection, URI, and Logging remain native lifecycle prerequisite or epilogue
operations, not a fifth business phase. P2/P4 receive zero or many chunks but
have exactly one EOS finalization.

A disruptive URI prerequisite may terminalize the transaction before P1 has
started. The adapter records the bounded, rule-correlated terminal decision
without fabricating a P1 begin/complete transition; its adapter event must
identify that pre-P1 provenance explicitly. A subsequent request-header
decision is P1 only when P1 actually began and completed.

## Canonical bounded state and FSM

<code>msconnector_transaction_contract</code> is the canonical metadata-only
record. It contains a bounded transaction ID, connector ID, host/host-instance
ID, current/last phase, request and response metadata, body counters,
engine decision, rule ID, host action, Safe/Strict mode, error class,
timestamps, response-commit state, and cleanup state. It contains no body
pointer or payload; chunks are borrowed only for their callback.

The Common contract does not retain a zero timestamp as a lifecycle value. If
an adapter has no clock value for a transition, the contract supplies a
nonzero local value and clamps it to the latest retained lifecycle timestamp.
This keeps receipt timestamps nondecreasing without reinterpreting an explicit
adapter timestamp or claiming clock synchronization between different hosts.

The contract keeps two deliberately separate bounded identifiers. Its
<code>transaction_id</code> is the byte-identical, validated host/request
key. Its
<code>canonical_transaction_id</code> is generated once per Common process as
<code>txc-&lt;monotonic-time&gt;-&lt;atomic-sequence&gt;</code>; it is unique for
contract ownership even when a host reuses the same external request ID. An
atomic sequence overflow fails transaction creation rather than falling back
to a lossy or shared identifier.

Admission is fail closed. A supplied transaction ID that cannot be copied as a
bounded canonical ID (for example empty, control-byte, surrounding-whitespace,
or oversized input) does not allocate a native engine transaction and leaves
no usable legacy phase state. The legacy `NULL` state-ID compatibility input is
deliberately distinct: it creates the internal bounded
`common-transaction` contract ID without normalizing any invalid supplied ID.
After a failed admission, legacy phase, bookkeeping, metadata, decision, and
cleanup calls reject rather than treating an all-zero record as a transaction.

An adapter profile's route ID (for example <code>haproxy-htx</code>) selects the
implementation; it is not the transaction's host ID. Common Runtime derives
the latter from the trusted mapped server endpoint as
<code>&lt;route&gt;@&lt;server-address&gt;:&lt;port&gt;</code>, falling back only to the
stable route ID when the host supplies no endpoint. Transaction and host IDs
remain internal metadata.

The explicit FSM allows only P1 -> P2 -> P3 -> P4. P2/P4 stay active from the
first chunk through EOS. It rejects duplicate, skipped, late, conflicting,
terminal, and cleaned phases. Cancel, timeout, body/header/event-limit, and
connector/protocol errors become terminal decisions. Early cleanup first records
a terminal <code>connector_error</code> with
<code>cleanup_incomplete</code>, then marks the transaction cleaned; it is
never silently accepted.

For P2/P4, a successful body append is ingestion into the already active
phase, not a new phase start: later bounded chunks resume that phase and only
the matching finish operation produces EOS. An adapter borrows a chunk only for
the Common call. Where its host can forward body data, it forwards the bounded
chunk immediately after the successful append; neither Common nor the adapter
keeps a cross-callback full body. The first successful next-stage write or host
commit is the monotonic P4 commitment boundary. An EOS-only result after that
boundary is late. For a healthy, completed P4 rule intervention, Safe records
<code>log_only</code>; an admitted Strict profile uses its actual, host-proven
abort even if the event sink fails. Native Reject and technical failures do
not qualify for Safe log-only handling; no path may fabricate a replacement
HTTP status.

Runtime-backed adapters apply an explicit Strict admission gate before serving
traffic. A <code>phase4_mode=strict</code> runtime rejects a selected profile
whose immutable <code>strict_post_commit_action</code> capability is zero. That
is a startup configuration failure, not a late <code>log_only</code> fallback.
The capability is set only for a source-backed host action; a direct adapter
that does not use the Common Runtime must enforce the same condition at its own
startup boundary.

Header aggregates are capped at 256 fields and 65536 bytes. Native engine
configuration owns body inspection limits and actions; independent resource
controls remain checked. Event JSONL is metadata-only and has a separate
16384-byte limit.

An exact native P2 body-limit rejection is a canonical, rule-ID-free deny:
it preserves the actual native status, such as 403 or 413, emits the bounded
<code>MSCONN_EVENT_BODY_LIMIT</code> event identity, carries no redirect and
terminalizes the transaction. Before commitment the host deny retains that
status; an earlier phase's rule correlation must not be inherited.

Independent transactions evaluate concurrently against the immutable loaded
engine and rules. A blocking mutex protects only the shared JSONL sink and
integrity hash chain; fallback transaction IDs use an atomic counter. Each
adapter serializes calls on one transaction and drains them before destroying
the runtime. A transaction keeps its storage until terminal cleanup.

## Finite request authorization

An explicitly request-only adapter may declare only the phases P1/P2 (mask `3`)
before native transaction creation. Its dedicated
`msconnector_transaction_contract_finish_request_authorization` operation
accepts exactly completed P1/P2 with no active phase or response commitment. It
does not synthesize P3/P4. Cancelled, denied, and failed terminal
transactions retain their terminal cause and use the same cleanup ownership.
Generic `finish` still requires all four phases (mask `15`). This finite
authorization contract does not qualify an unlimited request stream. Consumers must rebuild against the matching
[Common/Runtime headers](../README.md#response-observations-and-rule-metadata).

## Uniform decisions

| Decision | Host action | Event type | Rule ID | Failure policy | Cleanup |
| --- | --- | --- | --- | --- | --- |
| Allow | allow | <code>allow</code> | none | none | normal completion |
| Block | deny | <code>rule_block</code> | required | fail closed | terminal then cleanup |
| Redirect | redirect | <code>rule_redirect</code> | required | fail closed | terminal then cleanup |
| Rate limit | rate-limit | <code>rule_rate_limit</code> | required | fail closed | terminal then cleanup |
| Explicit log-only / validated late Safe P4 rule | log-only with visible status unchanged | <code>log_only</code> | required for the late Safe rule | optional event failure is warning-only; real failures remain terminal | native audit and cleanup remain required |
| Enforce / Strict | runtime-backed adapter: reject startup without a proven post-commit host action; otherwise deny pre-commit and use only the proven post-commit action | <code>enforce</code>; startup rejection has no transaction event | required | fail closed | terminal then cleanup |
| Engine timeout or unavailable | deny before commit; stop I/O after commit | <code>engine_timeout</code> / <code>engine_unavailable</code> | none | fail closed / stop I/O in every mode | terminal then cleanup |
| Invalid engine response | deny before commit; stop I/O after commit | <code>invalid_engine_response</code> | none | fail closed / stop I/O in every mode | terminal then cleanup |
| Native body-limit Reject | retain native status before commit; stop I/O after commit | <code>body_limit</code> | none | fail closed in every mode | terminal then cleanup |
| Host-resource/connector/protocol/early-cleanup error | deny before commit; stop I/O after commit | <code>connector_error</code> / <code>protocol_error</code> | none | fail closed / stop I/O in every mode | terminal then cleanup |
| Client cancel / upstream disconnect | abort affected connection or stream | <code>client_cancel</code> / <code>upstream_disconnect</code> | none | stop I/O | terminal then cleanup |

A disruptive rule decision without a bounded rule ID becomes
<code>invalid_engine_response</code>, never Allow. A post-commit host must not
invent a new status or silently upgrade Safe to enforcement.

## Optional late Safe rule events

Only a healthy, successfully completed P4 with a committed response and a
validated, causally correlated disruptive rule decision qualifies. Native
Reject, engine/API/processing errors, prior mandatory event errors and native
audit failures never qualify. Failure of this optional event's sink, short
write, serialization or event-only allocation is diagnosed as a warning; it
does not abort the response or create a persistent processing error. Native
audit completion and cleanup still run. Strict's supported post-commit abort
remains required even when its event sink fails. A missing event is not proof
of successful logging or native audit.

## Native intervention normalization

When a native adapter receives a disruptive <code>msc_intervention</code>, it
normalizes the status before recording the Common decision and before invoking
the host sink. This canonicalizes one native rule decision; it is distinct from
the <code>invalid_engine_response</code> error path for an engine, connector,
or protocol failure.

| Native intervention form | Canonical status |
| --- | --- |
| Nonempty redirect URL and a 3xx status | Preserve that 3xx status. |
| Nonempty redirect URL and any non-3xx status | HTTP 302. |
| No redirect URL and an allowed block status | Preserve that block status. |
| No redirect URL and every other status | The configured allowed <code>default_block_status</code>, otherwise HTTP 403. |

Adapters still validate and request-own any engine-provided redirect URL before
native cleanup. They must not expose an empty URL as a redirect, return a
successful or arbitrary 3xx status for a status-only intervention, or bypass
the normal Safe/Strict and response-commit policy after this canonicalization.

## Selected native product routes

| Connector | P1/P2 route | P3/P4 route | Profile |
| --- | --- | --- | --- |
| Apache | Native module | Native output filters | `native-httpd-module` |
| NGINX | Native access and body callbacks | Native header and body filters | `native-nginx-http-module` |
| HAProxy | HTX filter | HTX filter | `haproxy-htx` / `htx-filter` |
| lighttpd | Patched request-range hook | Patched response-entity hook | `lighttpd-patched` / `patched-native-lighttpd` |

## Phase 4 at the host

All four adapters follow the same steps:

1. Each body block is appended to the engine once, before it is forwarded.
2. The adapter holds a response of up to 64 KiB until Phase 4 is decided. The
   limit is `MSCONNECTOR_RESPONSE_HOLD_LIMIT` in
   `msconnector/response_hold.h`. Streaming media types are never held.
3. The real end of the response finishes Phase 4 exactly once. A length limit,
   a timeout, or a client disconnect is not an end of the response.
4. Before the response is committed, the status or redirect of the rule
   replaces it. After that, the mode selects between logging and an abort.

NGINX reads file-only buffers into one reusable 32 KiB range. A malformed or
short file read fails closed before anything of that buffer is forwarded.

The result for the client, the exempt responses, and the host settings are in
[What the client sees when a Phase-4 rule matches](../../docs/phase4-response-result.md).

## Safety and validation boundary

- Native inspection policy and independent header, storage and event resource guards remain enforced; the optional late Safe event exception above adds no body-size policy.
- Event JSONL contains counters and bounded metadata only, never body payloads.
- Event JSONL and its corresponding integrity hash redact a non-empty literal
  query as `?<redacted>` while preserving the raw URI for WAF processing.
  Historical event or audit logs may still contain query secrets; restrict
  access and rotate them according to the retention policy.
- P3 completes before response commitment; commit is monotonic and rejected after finish.
- Named integration modes resolve to an exact profile; unknown modes do not fall back.
- All error, cancel, timeout, expiry, and normal paths use canonical cleanup.

The Common unit tests (`make test-common-unit`) and the Framework contract tests
exercise the retained profiles, valid and invalid sequences, limits, invalid
decisions, cancel, timeout, and cleanup. Native host builds and live tests are
separate from these unit checks.

## Related references

- [Common design](design.md)
- [Architecture](../../docs/architecture.md)
- [Apache connector guide](../../docs/connectors/apache.md)
- [NGINX connector guide](../../docs/connectors/nginx.md)
- [HAProxy connector guide](../../docs/connectors/haproxy.md)
- [lighttpd connector guide](../../docs/connectors/lighttpd.md)
