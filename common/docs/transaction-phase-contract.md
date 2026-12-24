# Shared transaction and phase contract

**Language:** English | [Deutsch](transaction-phase-contract.de.md)

Status: current Common contract; source-backed adapter boundary

Architecture rationale: [ADR-003](../../docs/decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md)

## Authority and derived P1–P4 meaning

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
correlation key used by MRC1 and response companions. Its
<code>canonical_transaction_id</code> is generated once per Common process as
<code>txc-&lt;monotonic-time&gt;-&lt;atomic-sequence&gt;</code>; it is unique for
contract ownership even when a host reuses the same external request ID. An
atomic sequence overflow fails transaction creation rather than falling back
to a lossy or shared identifier. Neither identifier is sent across the
response-observer boundary.

Admission is fail closed. A supplied transaction ID that cannot be copied as a
bounded canonical ID (for example empty, control-byte, surrounding-whitespace,
or oversized input) does not allocate a native engine transaction and leaves
no usable legacy phase state. The legacy `NULL` state-ID compatibility input is
deliberately distinct: it creates the internal bounded
`common-transaction` contract ID without normalizing any invalid supplied ID.
After a failed admission, legacy phase, bookkeeping, metadata, decision, and
cleanup calls reject rather than treating an all-zero record as a transaction.

An adapter profile's route ID (for example <code>ext_authz</code>) selects the
implementation; it is not the transaction's host ID. Common Runtime derives
the latter from the trusted mapped server endpoint as
<code>&lt;route&gt;@&lt;server-address&gt;:&lt;port&gt;</code>, falling back only to the
stable route ID when the host supplies no endpoint. Transaction and host IDs
remain internal metadata. A request-only service returns only
<code>x-msconnector-response-handle</code>: a server-generated, 32-byte random
capability encoded as 64 lower-case hexadecimal characters. It is not derived
from <code>x-request-id</code>, and neither transaction nor host ID crosses the
response-observer boundary.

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
controls remain checked. The response-companion registry holds at most 64
pending capabilities by default. Admission reserves one of 128 total Runtime
companion positions by default, counting pending handoffs and active sessions
together. The Common Runtime keys <code>response_companion_pending_limit</code>
and <code>response_companion_total_limit</code> select other limits with
1 &lt;= pending &lt;= total &lt;= 1024; <code>response_companion_ttl</code>
selects the capability lifetime between 1000 and 600000 ms (default 30000).
See [Common connector configuration](../../examples/common/common-connector-configuration.md).
A successful
<code>CLAIM</code> atomically transfers ownership to the active session and
immediately releases its pending reservation. The live transaction keeps a
stable address within a bounded pool shared by pending and active companions.
Running responses therefore leave pending handoff capacity available within
the total admission budget. The Runtime-backed MRC1 listener permits the total
limit plus 16 connection workers (144 by default), including headroom for claim
and cleanup traffic. The generic backend listener
retains its separate 64-worker limit. These bounded budgets can still reject
requests under sustained overload; admission fails closed.

Each rejected handoff increments exactly one registry counter:
<code>pending_limit_rejections</code> when the pending limit is reached,
otherwise <code>total_limit_rejections</code> when all total positions are
occupied. The
error code and message are unchanged. The Runtime also writes at most one line
per second per registry to <code>stderr</code>, for example
<code>msconnector warning: response companion capacity exhausted: limit=pending pending=64/64 occupied=64/128 pending_limit_rejections=1 total_limit_rejections=0 suppressed=0</code>.
<code>suppressed</code> counts the rejections whose line was withheld since the
previous line. The line carries counts only, never request data or handles.
<code>msconnector_runtime_response_companion_registry_stats()</code> returns the
current occupancy and both counters for monitoring integrations. The
capacities themselves remain fixed.

The registry creates a random opaque handle at handoff and permits exactly one
claim. Canonical transaction IDs and handles are checked against both pending
and active ownership. A monotonic TTL bounds ownership (30 seconds by the
supplied request-only adapters). Expiry, cancel, release, and shutdown detach
ownership before cleanup. A missing, expired, malformed, or replayed handle
yields the same bounded correlation failure to the peer. Event JSONL remains
metadata-only and has a separate 16384-byte limit.

An exact native P2 body-limit rejection is a canonical, rule-ID-free deny:
it preserves the actual native status, such as 403 or 413, emits the bounded
<code>MSCONN_EVENT_BODY_LIMIT</code> event identity, carries no redirect and
terminalizes the transaction. Before commitment the host deny retains that
status; an earlier phase's rule correlation must not be inherited.

A live handoff records <code>handed_off</code> until the trusted observer
atomically claims it for P3; only then can companion-only P3/P4 advance the
FSM. Registry locks protect only short ownership changes, not native engine
work. Independent transactions evaluate concurrently against the immutable
loaded engine and rules. A blocking mutex protects only the shared JSONL sink
and integrity hash chain; fallback transaction IDs use an atomic counter.
Each adapter serializes calls on one transaction and drains them before
destroying the runtime. Active sessions retain stable storage until terminal
cleanup. CLAIM releases the pending reservation while retaining the bounded
active slot, which is released once at cleanup. An expired entry already leased
to a companion remains owned by that session: a duplicate CLAIM or pending
expiry cannot detach or free it during native processing. Unleased entries may
expire and be detached before native cleanup; their owner handles release or
cancel even after shutdown closes admission. Shutdown refuses to free an in-use
entry and requires active observers to quiesce before draining pending handoffs.
The private <code>MRC1</code> UDS protocol
uses a fixed 12-byte frame header, bounded frames, a required first
<code>CLAIM</code>, P3 headers, monotonic commit, bounded P4 chunks, one EOS,
then outcome and release/cancel. It carries only the opaque handle at CLAIM.
Its generic payload maximum remains 65536 bytes. Only
<code>RESPONSE_HEADERS</code> may use a payload of up to 66630 bytes, so the
fixed MRC1 fields and up to 256 field-length prefixes can carry Common's
65536-byte logical name/value aggregate. This does not raise the logical
header limit: decoders still reject more than 256 fields or more than 65536
aggregate name/value bytes, and every other opcode remains limited to 65536
payload bytes.
The MRC1 family currently requires protocol version 3. Its one-byte
<code>CANCEL</code> payload is a canonical terminal cause:
<code>0=client_cancel</code>, <code>1=upstream_disconnect</code>,
<code>2=connector_error</code>, <code>3=protocol_error</code>,
<code>4=engine_timeout</code>, <code>5=engine_unavailable</code>, and
<code>6=invalid_engine_response</code>. Values 0 and 1 retain their lifecycle
meaning; values 2--6 invoke the Common failure path with that exact error
class. An observer/listener version mismatch, an unknown cause, or an observer
that cannot speak v3 is fail closed: there is no v1/v2 or capability fallback.
An unexpected private-socket EOF is a connector error, never guessed to be an
upstream disconnect; a real upstream disconnect must be sent explicitly as
cause 1 before the peer closes.
An MRC1 result carries the canonical decision's HTTP status, not an
acknowledgement status: successful <code>allow</code>, <code>log_only</code>,
<code>drop</code>, and <code>connection_abort</code> may therefore carry
<code>0</code> when no HTTP response exists. A receiver must accept precisely
those statusless success cases for a decision-bearing operation and reject a
statusless successful <code>deny</code>, <code>redirect</code>,
<code>error</code>, or <code>unsupported</code> decision. The sole protocol
exception is the successful <code>CANCEL</code> or <code>RELEASE</code> ACK:
it has no engine decision and therefore uses the statusless <code>error</code>
sentinel. An adapter may accept that sentinel only for those two cleanup
operations, never for P1--P4. Nonzero MRC1 statuses are canonical HTTP
statuses from <code>100</code> through <code>599</code>, never an
acknowledgement code or an arbitrary three-digit value.
Version 3 reserves bit 0 of RESULT payload byte 3 for a native response-body
limit rejection. The sender derives it only from a typed native body-limit
decision in response-body phase. It is valid only on successful
<code>RESPONSE_EOS</code> or <code>OUTCOME</code> results with
<code>deny</code>, HTTP 403, no error, and empty rule-ID and redirect fields.
Unknown bits and inconsistent operation, decision, status or text fields are
protocol errors. Cleanup acknowledgements carry no body-limit flag. HAProxy
uses the flag to stop post-commit output even in Safe or Off; it never infers
a native limit from HTTP 403 or an empty rule ID alone. The Envoy and Traefik
Go response observers require v3 but currently reject typed limit results
fail closed; this does not qualify clean native Reject handling in those routes.

A successful HAProxy Strict or typed Reject intervention is distinguished from
a technical failure. Its clean action log requires successful terminal
<code>RELEASE</code>/close. A rejected, timed-out or disconnected release
retains a technical error and still stops output. Calling a stream-abort
primitive does not manufacture an observed <code>OUTCOME</code>; client-visible
termination and healthy follow-up traffic require independent host/wire evidence.

The Common listener requires an absolute, canonical, owner-only parent
directory, creates a 0600 socket, records its exact inode for cleanup, and on
Linux checks <code>SO_PEERCRED</code> for every peer; unsupported identity
platforms fail closed rather than falling back to TCP or mode bits alone.

A successful MRC1 handoff also requires that this private listener is live at
the moment ownership moves. <code>msconnector_response_companion_transport_ensure_running</code>
is the shared precondition: after a terminal <code>poll</code> or
<code>accept4</code> exit it joins and cleans the prior listener before it
starts a fresh private socket. Envoy ext_authz and Traefik forwardAuth cannot
treat a cached ready flag as proof, and the direct HAProxy SPOE/SPOP handoff
uses the same precondition before backend admission. An incomplete cleanup or
failed restart is a fail-closed connector error: no opaque handle is issued,
no transaction is handed off, and no transport, version, or capability
fallback is allowed.

## Finite request authorization

An explicitly request-only adapter may declare direct phases P1/P2 (mask `3`)
and no companion phases before native transaction creation. Its dedicated
`msconnector_transaction_contract_finish_request_authorization` operation
accepts exactly completed P1/P2 with no active phase, response commitment, or
handoff. It does not synthesize P3/P4. Cancelled, denied, and failed terminal
transactions retain their terminal cause and use the same cleanup ownership.
Generic `finish` still requires all four phases (mask `15`). This finite
authorization contract does not qualify a response companion or an unlimited
request stream. Consumers must rebuild against the matching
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

## Ten logical connector solutions

| Solution | P1/P2 route | P3/P4 route | Current boundary |
| --- | --- | --- | --- |
| Apache | native module | native filters | Direct contract; each bounded response-data bucket is appended once. Safe and Strict keep up to 64 KiB back until P4 has decided; beyond that, and in Off, buckets pass to the next filter at once. The terminal EOS fragment finishes P4 exactly once; a later result follows the common post-commit policy. |
| NGINX | native access/body callbacks | native header/body filters | Direct contract; file-backed request bodies contribute their actual file offset to P2's bounded counter. File-only P4 buffers are read into one reusable 32 KiB scratch range and appended exactly once; malformed or short file reads fail closed before forwarding. |
| HAProxy HTX | HTX filter | HTX filter | Direct profile <code>haproxy-htx</code> / <code>htx-filter</code>. |
| HAProxy SPOE/SPOP | SPOP notifications | mandatory native-HTX response companion | Common profile <code>haproxy-spoe-spop</code> / <code>spoe-spop-agent</code> routes P1/P2 directly and P3/P4 through the companion. Raw SPOP notifications, including optional response headers, are not a response DATA/EOS boundary; native-HTX is selected only through an explicit fail-closed private-UDS/peer-identity/body-limit gate and has current-source local harness evidence. |
| Envoy ext_authz | authorization service | mandatory MRC1 response companion | Same live Common/native transaction is retained behind a single-claim opaque handle; the Envoy response observer supplies P3/P4. |
| Envoy ext_proc | ext_proc CGo Common bridge | ext_proc CGo Common bridge | Direct streaming profile <code>envoy-ext-proc</code> / <code>ext_proc</code>. |
| Traefik forwardAuth | authorization service | mandatory MRC1 response companion | Same live-transaction, bounded-capacity, TTL-bounded opaque-handle P3/P4 model as ext_authz; the response-observer middleware supplies P3/P4. |
| Traefik Native UDS | native middleware | native middleware | Direct profile <code>traefik-native-uds</code> / <code>native-traefik-middleware</code>. |
| lighttpd Stock | traffic-owning Common Runtime sidecar | same sidecar | Canonical profile `lighttpd-stock` / `stock-lighttpd-sidecar`: a private loopback HTTP/1.1 sidecar owns the complete exchange, forwards each bounded P4 chunk after append once the [response hold](../../docs/phase4-mode-budget.md#response-hold) has ended, and finishes P4 once at EOS. The native `stock-lighttpd` route is an explicit noncanonical P1/P3 compatibility translation, never a fallback. |
| lighttpd Patched | patched request-range hook | patched response-entity hook | Direct profile <code>lighttpd-patched</code> / <code>patched-native-lighttpd</code>. |

<code>ext_authz</code> and <code>forwardAuth</code> are each one logical
connector solution. The companion retains the same native rule transaction,
not a reconstructed P1/P2 snapshot, so P3/P4 evaluate with the same request
context. The authorization response handle may travel only along the local
response-observer chain. For Envoy, that is its internal upstream-header path
to the immediately following observer, which strips the header before the real
application upstream; Traefik keeps it within the local observer chain. Envoy uses
the supplied private-UDS ext_proc response-observer process; Traefik uses the
supplied local response-observer middleware after forwardAuth. Both observers
send P3 before host commitment, P4/EOS after it, record a late result only as
log-only, and close/cancel on malformed results or cleanup failure. A
configuration that omits either observer has no P3/P4 coverage and is a
configuration error, not a reason to label P3/P4 as not-applicable. The
provided Envoy harness requires the observer binary and its owner-only socket;
the live filter is fail-closed when that observer cannot serve a request.

The source includes the Common MRC1 listener and the Envoy/Traefik observer
artifacts and wiring templates. They are source/component evidence, not a
claim that a particular deployed Envoy or Traefik instance has loaded the
templates or produced live host traffic. Operators must create the private
parent directory, wire the handle header only along the local chain, start the
response observer before the request-only authorization service, and quiesce
the observer and companion before runtime shutdown.

The Envoy deployment additionally carries a fixed local
<code>x-msconnector-terminal-authz: 1</code> marker on a terminal ext_authz
P1/P2 reply. The response observer permits a response-only callback only when
that exact marker is present and no observer request phase was seen; it strips
the marker before the client. A missing handle alone is always fail-closed.
Before response commitment, neither supplied Envoy nor Traefik response
observer has a demonstrated stream-reset primitive through its host adapter:
a statusless <code>drop</code> or <code>connection_abort</code> is therefore
recorded as the actual fail-closed HTTP deny and returned as HTTP 503, never
reported as a reset or silently converted to HTTP 200. After commitment, the
canonical Safe/log-only late-outcome rule applies only to valid P4 rule
interventions; native Reject and technical failures remain failures.

Stock lighttpd is different from those request-only protocols: the selected
`stock-lighttpd-sidecar` is the traffic owner. It accepts only explicitly
configured literal loopback (`127.0.0.1`) HTTP/1.1 connections, keeps one
bounded worker exchange, and forwards to the private unchanged Stock backend.
The worker owns P1--P4 and cleanup in one process, so no cross-process
correlation handle or TTL registry is needed. The native Stock module route
remains an explicit P1/P3-only compatibility translation and must not be
silently enabled beside, or substituted for, the sidecar. Sidecar event JSONL
contains only bounded metadata and counters; request or response body payloads
never enter events.

## P4 implementation and evidence matrix

This matrix records the ten logical solutions, not a replacement host profile.
<code>implemented</code> means that the shared contract is present in the
selected source/adapter boundary; <code>verified</code> means that this task
actually ran the stated bounded component check; <code>pending</code> means
that direct host/runtime evidence is still required. It does not promote source
evidence to a production claim.

| Logical solution | P4 state | Current evidence and boundary |
| --- | --- | --- |
| Apache | implemented | The bounded response hold, progressive forwarding after it, and one EOS finish are source-wired and covered by the focused wiring test; no current native Apache host run is claimed. |
| NGINX | implemented | Its native filter appends NGINX's memory-authoritative current range or bounded file-only scratch chunks, holds at most 64 KiB in Safe and Strict before it forwards the chain, and finishes P4 at actual EOS. A malformed or short file read fails closed before forwarding; fresh native-host runtime evidence is pending. |
| HAProxy HTX | implemented | The native HTX profile maps current body blocks and HTTP end-of-message to the shared contract; strict post-commit wire behavior remains separate host evidence. |
| HAProxy SPOE/SPOP | implemented | The logical solution requires the mandatory private HTX P3/P4 companion. Bare SPOP is unsupported for response DATA/EOS and is never a P4 fallback. |
| Envoy ext_authz | implemented | The logical solution requires its single-claim response observer. Bare ext_authz is unsupported for upstream response phases and is never marked not applicable. Its runtime rejects Strict admission until a post-commit host action is proven. |
| Envoy ext_proc | implemented | The streamed ext_proc profile maps response headers, bounded body chunks, and EOS to the shared contract. Its runtime rejects Strict admission until a post-commit host action is proven. |
| Traefik forwardAuth | implemented | The logical solution requires its response-observer middleware. Bare forwardAuth is unsupported for upstream response phases and is never marked not applicable. Its runtime rejects Strict admission until a post-commit host action is proven. |
| Traefik Native UDS | implemented | The direct native UDS profile owns P3/P4 and EOS under the shared contract. Its runtime rejects Strict admission until a post-commit host action is proven. |
| lighttpd Stock | verified | The traffic-owning private-loopback sidecar's actual 11-test component run covers multi-chunk P2/P4, EOS, Safe/Strict late behavior, limits, cancel, cleanup, and reuse; it is not an unmodified native Stock-host run. |
| lighttpd Patched | pending | The patched identity-entity source/build path has the shared hook contract, but no current selected host P4 runtime evidence is attached. Its runtime rejects Strict admission until a post-commit host action is proven. |

The raw response-blind protocol boundaries (SPOP, bare ext_authz, and bare
forwardAuth) are <code>unsupported</code> for P4 rather than
<code>not_applicable</code>. Their mandatory companions make the listed
logical connector solution P1--P4 complete without reconstructing a
transaction or silently falling back.

## Safety and validation boundary

- Native inspection policy and independent header, storage, registry and event resource guards remain enforced; the optional late Safe event exception above adds no body-size policy.
- Event JSONL contains counters and bounded metadata only, never body payloads.
- Event JSONL and its corresponding integrity hash redact a non-empty literal
  query as `?<redacted>` while preserving the raw URI for WAF processing.
  Historical event or audit logs may still contain query secrets; restrict
  access and rotate them according to the retention policy.
- P3 completes before response commitment; commit is monotonic and rejected after finish.
- Named integration modes resolve to an exact profile; unknown modes do not fall back.
- All error, cancel, timeout, expiry, and normal paths use canonical cleanup.

The focused contract test exercises the ten profiles, valid and invalid
sequences, duplicate and missing phases, body/header/event-limit policy,
invalid decisions, cancel, timeout, cleanup, parallel registration, and reuse.
The live companion component test additionally exercises ownership handoff and
claim, P3/P4, TTL expiry, cancel, parallel transactions, stream reuse, and
shutdown cleanup. Native host compilation and live transport evidence remain
separate from these unit/component checks.

## Related references

- [Common design](design.md)
- [Architecture](../../docs/architecture.md)
- [Envoy connector guide](../../docs/connectors/envoy.md)
- [Traefik connector guide](../../docs/connectors/traefik.md)
- [lighttpd connector guide](../../docs/connectors/lighttpd.md)
