# Apache Connector

**Language:** English | [Deutsch](apache.de.md)

## Current status — 2026-12-15

🟡 **Yellow:** The pinned 2026-12-15 HTTP/1.1 basic host run passed 2/2
selected cases. A separate Framework candidate passed 9/9 native HTTP/2 wire cases; that adapter is not pinned in the Parent yet. The central
[readiness report](../../reports/current/readiness.md) remains open because
neither six-connector core run passed. The [detailed test report](../../reports/testing/2026-12-15-apache-test-results.md)
lists executed counts and their limits. Complete chunked Phase-2 backend
receipts across all routes and compressed-response inspection remain open.

## Start here

Apache uses one direct logical profile: `apache`, implemented as the native
httpd module route. Start with the [Apache examples](../../examples/apache/README.md),
prefer the `safe` configuration while learning the full P1–P4 shape, and use
the root build/configuration targets rather than invoking local harness pieces
individually.

Response-body processing and late intervention depend on the real host
lifecycle. A source-level Phase-4 path or Strict setting is not by itself proof
of a client-visible late abort.

## Overview

Apache uses the selected <code>native-httpd-module</code> route: an Apache HTTPD
module built through APXS and bound to libmodsecurity v3 public APIs. This guide
describes the selected HTTP/1.1 P1--P4 core only. It does not claim production
readiness, CRS verification, complete HTTP/2/HTTP/3 coverage, a complete
matrix, or strict verification for every phase.

## Architecture and ownership

Productive source is under <code>connectors/apache/src/</code>; Autotools/APXS
inputs and host-specific build glue remain under <code>connectors/apache/</code>.
Apache owns configuration hooks and merge, request hooks, input/output filters,
log-transaction handling, bucket brigades, APR lifetimes, and host intervention
mapping. Common supplies connector-neutral configuration, parser, mapper, rule
metadata, and payload-safe event primitives; it does not own Apache objects.

| Lifecycle area | Selected Apache responsibility | Boundary |
| --- | --- | --- |
| P1/P2 | Map request metadata and process request bodies through the input path | Finalize request-body processing at EOS |
| P3 | Map response headers before the committed response boundary | Preserve original and visible status context |
| P4 | Append each bounded data bucket once and immediately pass the normalized pre-EOS prefix to the next filter | Only the terminal EOS fragment waits for one Phase-4 finish; next-filter forwarding is the source commitment boundary |
| Logging | Emit metadata-only events and release transaction state | Event payloads do not contain response bodies |

### Request body before the Phase 2 verdict

In the selected streaming mode the input filter forwards every inspected
bucket to its reader immediately and finalizes P2 at end of stream. A
consuming handler such as <code>mod_proxy</code> can therefore receive body
bytes before the P2 verdict: a P2 block aborts the request, but buckets
already forwarded are not recalled. The opt-in pre-forward verdict gate
that would hold the body until the P2 result exists as
[design only](apache-phase-gate-plan.md) and is not executed. Blocking
profiles do not keep the request body from the handler until that gate is
implemented and verified on a host run.

Each successfully created native <code>Transaction</code> is owned by the
primary Apache request that created it. The adapter publishes it only after
creation succeeds, registers normal cleanup on that request's
<code>r-&gt;pool</code>, and clears the owner note and native pointer before
<code>msc_transaction_cleanup</code> runs. This is a source-level lifecycle
contract, not runtime evidence. Separate top-level requests on a keepalive
connection receive separate request pools and transactions. Subrequests retain
their existing deliberate reuse of the primary context. Normal internal
redirects and pre-output ErrorDocuments fail closed: the transaction cannot
safely be rebound from the source URI, headers, and body to a target request
through the public libModSecurity C API. The only exception is one synchronous,
Apache-core-marked local ErrorDocument hop while the terminal output guard is
<code>EMITTING</code>, with the Apache <code>no_local_copy</code> marker and a
matching immediate predecessor status/<code>REDIRECT_STATUS</code>; the guard
rejects a second hop.

## Build

Use [the Apache compiler guide](../build/compilers/apache.md) for APXS,
libmodsecurity discovery, build roots, toolchain prerequisites, and
troubleshooting. Build and config-load success are distinct from traffic
execution. Code-local source ownership and narrow harness notes remain in
[the Apache source guide](../../connectors/apache/README.md).

## Configuration

Apache host directives are registered by the module and differ from
ModSecurity Engine directives. The complete source-backed syntax, defaults,
contexts, merge rules, examples, and validation notes are in the
[Apache configuration reference](../../examples/apache/configuration-reference.md).

Use Off, Safe, Strict, DetectionOnly, and Disabled profiles only for their
documented purpose. <code>SecRuleEngine</code> is an engine setting, not the
same as the Apache connector enable/disable directive.

## P1--P4 lifecycle and late behavior

The native module processes P1 through P4 on its host hooks and filters. P3 can
act before the response is committed when the selected case and host state
permit it. Normal P4 rule evaluation finishes at EOS through a progressive
output path: every response-data bucket is appended once, pre-EOS FLUSH and
other Apache metadata are preserved, and the normalized pre-EOS prefix is
passed immediately to the next filter. The filter retains no full response
brigade; only the terminal EOS fragment waits for the single
<code>msc_process_response_body</code> call and late-action resolution.

Response inspection depends on connector <code>modsecurity on</code>, the
loaded <code>SecRuleEngine</code> mode, <code>SecResponseBodyAccess</code>, and
the engine MIME selection through <code>SecResponseBodyMimeType</code> and
<code>SecResponseBodyMimeTypesClear</code>. The adapter has no separate MIME
allowlist; it passes each complete data bucket to the engine, which owns the
inspection policy. Body counters protect arithmetic and lifecycle state;
they do not prove that the engine inspected every appended byte.

The connector has no body-size option, default, or inspection-prefix cap.
Configure engine <code>SecResponseBodyLimit</code> and
<code>SecResponseBodyLimitAction</code> in the loaded rules. The Safe example
explicitly sets 1048576 bytes (1 MiB) with <code>ProcessPartial</code>; that is
an example engine policy, not a connector hard limit. Request inspection limits
likewise belong to engine <code>SecRequestBodyLimit</code>,
<code>SecRequestBodyNoFilesLimit</code>, and <code>SecRequestBodyLimitAction</code>.
Independent host resource limits remain separate.

An engine body-limit <code>Reject</code> detected during append triggers
one-shot failure finalization before forwarding the current brigade or
appending another bucket, even before host EOS. This is not successful EOS
completion. Before commit the native status can terminate the response; after
commit the filter aborts the connection in every connector mode, including
Safe. Ordinary late rule interventions use the shared post-commit policy.
A failure cannot rewrite a prefix already passed to the next filter.

<code>r-&gt;sent_bodyct</code> and
<code>eos_sent</code> are not used as commit proof because upstream/core paths
can set them before this filter releases output. The next-filter invocation is
the source contract's monotonic commitment boundary; the filter also keeps its
own EOS-release guard and Apache <code>r-&gt;bytes_sent</code> metadata.

Normal P4 rule evaluation is not per chunk: it finishes at EOS, with the
terminal inspection-failure exception above. A progressive P4
path therefore does not claim a reliable pre-commit P4 deny or redirect after
a response prefix was released; P3 remains the response-header pre-commit
decision point. Off preserves native intervention handling without the additional
late policy. Safe resolves a disruptive EOS result as
<code>log_only</code> and preserves the already-forwarded response. Strict
uses <code>abort_connection</code>. Source wiring for that abort remains no
proof of a client-visible abort.

| P4 question | Required observation |
| --- | --- |
| Rule observed | Real host phase-4 rule observation with the selected rule/profile |
| Progressive prefix | A client-visible first byte before response EOS, preserved FLUSH/metadata, and one append per data bucket |
| Pre-commit P4 deny | A host-specific commitment proof; this progressive Apache source does not declare one after a prefix is passed |
| Safe late result | Requested action, actual <code>log_only</code>, unchanged visible status, and late flag |
| Strict late result | Actual abort action and host/client evidence of the recorded abort |

## Testing and evidence

Use <code>make check-config-apache</code> for the selected configuration and
<code>make full-lifecycle-apache</code> for a selected lifecycle run. Inspect
the run-scoped result, assertion, host-log, and metadata-only phase event
artifacts rather than inferring runtime behavior from source or a build. The
focused H1/H2 evidence placeholder is
<code>ci/runtime/lifecycle/run-apache-phase4-response-regression.sh</code>;
record its run-scoped output only after execution. This guide does not claim an
H1 or H2 pass merely because the source contract or runner exists.

The shared test model, status vocabulary, privacy rules, and aggregate
boundaries are in [Testing and evidence](../testing-and-evidence.md).

## Operations and troubleshooting

Run Apache with an explicit external build/runtime/evidence root and protect
host logs and rule inputs. For a config failure, first inspect APXS and
libmodsecurity discovery plus the selected config-check output. For a P4
question, inspect the phase event and commit/EOS context before interpreting an
HTTP status.

## Limitations and compatibility

Apache v2-style names are not automatically native Apache v3 connector
directives. Use the registered module syntax and the complete reference rather
than assuming a legacy directive, merge rule, or expression is portable. P4
response-body and post-commit behavior remain evidence-gated; a rule match,
source branch, or historical matrix is not a promotion. The progressive Apache
path is a bounded adapter translation, not a generic connector buffering model
or a claim of a client-visible late abort.

## Related references

- [Architecture](../architecture.md)
- [Configuration](../configuration.md)
- [Operations and security](../operations-and-security.md)
- [Apache configuration reference](../../examples/apache/configuration-reference.md)
