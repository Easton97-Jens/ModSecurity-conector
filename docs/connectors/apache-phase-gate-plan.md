# Apache: pre-forward verdict gate

**Language:** English | [Deutsch](apache-phase-gate-plan.de.md)

This is a historical C-route design and a Rust acceptance target, not a result
for the current native Apache crate. The [Rust Apache lifecycle](../../modsecurity-connectors/apache/README.md#directives-and-lifecycle)
already uses private APR body spool/replay; GETLINE, the full filter-mode matrix,
and complete profile acceptance remain open. No Rust profile is fully accepted
(0/10).

At revision `b74a6c56`, [request fixups](../../connectors/apache/src/mod_security3.c) finish P2 early only for bodyless requests. `MODSECURITY_IN` otherwise forwards inspected buckets to its caller and finalizes P2 at EOS. The [output filter](../../connectors/apache/src/msc_filters.c) calls its response-header processor before handling the response brigade; that ordering is source evidence, not proof on a running host.

## Bounded implementation

- Add an explicit opt-in; preserve the current streaming input mode by default.
- In the primary request, after P1 and before invoking a consuming handler, read the body through Apache's framing filters into bounded private storage. Use the existing engine body policies; any separate host storage ceiling is an explicit upper bound and never means “inspect only a prefix and allow.” On read, limit, or engine failure no body reaches the handler.
- Run the existing P2 finalizer exactly once. Only after allow, install or release replay. Preserve request metadata, body bytes, blocking and non-consuming reads, EOS, and request-pool cleanup. Validate GETLINE, SPECULATIVE and partial reads. Keep subrequest and internal redirect protections; don't re-inspect replay.
- Do not use `KeptBodySize` as proof of the gate. Apache's [mod_request implementation](https://github.com/apache/httpd/blob/2.4.x/modules/filters/mod_request.c) inserts a retention filter and its replay handles READBYTES and GETLINE; it does not by itself establish the required pre-handler P2 verdict or all input-mode semantics.
- Keep P3 before committing application headers/body. P4 inspects incrementally, does not hold the complete response, and cannot recall already emitted bytes. Preserve existing late-action policy.

## Host acceptance

Use the [Rust Apache route and its bounded host evidence](../../modsecurity-connectors/apache/README.md#observed-verification-and-remaining-work)
and an isolated handler that records entry and body receipt. Verify an ordinary
allowed request arrives unchanged; a harmless P2 rule denial and input/limit
failures do not invoke the handler. Cover bodyless, fixed-length, chunked,
keep-alive and each supported read mode. Verify P3 denial emits no application
headers/body; verify a flushed first response part reaches the client while the
handler still has a later part pending. Record exact versions, configuration,
client result, engine action, handler observations and flush timing. The
existing scoped host run does not establish this complete acceptance matrix.
