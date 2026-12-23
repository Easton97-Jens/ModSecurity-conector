# Rust HAProxy SPOP agent

**Language:** English | [Deutsch](README.de.md)

`haproxy_modsecurity_spoa` runs the existing shared Core Runtime on one native
owner. A complete SPOP request runs P1/P2; an allowed request publishes an opaque
`response_handle` for private MRC1-v3 P3/P4 on the same original native context.
All engine calls use the native bridge and modsecurity-rs. The Rust HTX filter
and complete actual HAProxy host acceptance remain unfinished.

## Start and configuration

Build with the explicit external SDK and target directories described in the
[workspace guide](../README.md). The selected tested SDK is libModSecurity
3.0.19; the native bridge requires at least 3.0.18.

```ini
enabled=on
rules_file=/private/haproxy/modsecurity.conf
event_path=/private/haproxy/events.jsonl
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=safe
response_companion_pending_limit=64
response_companion_total_limit=128
response_companion_ttl=30000
```

```sh
MSCONNECTOR_HAPROXY_SPOP_RUN_ID=operator_run-1 \
  "$CARGO_TARGET_DIR/debug/haproxy_modsecurity_spoa" \
  --config /private/haproxy/runtime.conf \
  --listen 127.0.0.1:18190 \
  --companion-socket /private/haproxy/response.sock
```

The private socket parent must already be an absolute, owner-controlled 0700
directory. Core checks ancestors, ownership and symlinks, creates a 0600 socket,
checks actual kernel peer UID/GID against the service's effective identity and
removes only its own socket inode. Binding succeeds before readiness or any
handle publication. Cross-identity peers require further operational work.

| Option | Meaning/default |
| --- | --- |
| `--config PATH` | Required shared Runtime configuration |
| `--listen ADDRESS` | Required literal `127.0.0.1`, nonzero port |
| `--companion-socket PATH` | Required absolute private MRC1 endpoint |
| `--max-connections N` | SPOP sockets including pending I/O/health checks; default 16, range 1..64 |
| `--io-timeout-ms N` | Whole SPOP read/write budget and signal grace; default 2000, range 1..300000 |
| `--max-sessions N` | Accepted TCP/SPOP sessions before draining, including health checks; default 0/unlimited |
| `--check-config` | Load/check the config and native rules, then exit; requires `--config` |

These are bounded single-owner options, not the retained C worker/default/CLI
contract. Runtime companion quotas retain their existing maximum 1024. Pending
claim time is at most five seconds or the configured shorter TTL; a claim starts
the configured whole-context TTL. MRC1 frame I/O uses positive
`late_intervention_timeout`, otherwise the SPOP I/O budget. Operator run IDs are
at most 80 ASCII letters/digits or `._-`; SPOP/HTTP fields cannot select them.
Static/expression transaction-ID overrides are refused: the validated HAProxy
unique ID is the original transaction/event ID. Core's separately generated
canonical context ID and opaque handle remain unchanged. HTTP headers retain
their original names/values; no synthetic request-ID header is inserted.

## Wire and ownership boundary

The service shares the existing SPOP 2.0 frame/HELLO/sample decoder. It advertises
no fragmentation or pipelining capability. Frames are at most 65536 bytes;
request IDs at most 63 bytes and targets at most 4095 bytes. Real sampled client
and server endpoints, HTTP version, headers, body field and exact `body_len` are
required. Binary and text header samples must agree if both are supplied.
Only complete HTTP/1.0, HTTP/1.1 and HTTP/2.0 samples enter native processing.
HTTP/2 needs an explicit Content-Length even for zero bytes; empty HTTP/1 may
omit it. Ambiguous lengths, Transfer-Encoding and incomplete samples receive
fail-closed admission ACKs, without invented native limits or EOS.

ACKs retain transaction-scoped `blocked`, `action`, `status`, `phase`, `rule_id`,
`redirect_url`, fixed public `error` and optional `response_handle` fields.
The original unclaimed context stays guarded through the complete ACK write.
Partial/error/deadline/cancel drops revoke it with the actual technical cause;
an observer that already claimed it retains ownership. Encoding, queueing or an
ACK write is no evidence that HAProxy emitted an HTTP status or stopped a client.
Only the trusted MRC1 peer can report an OUTCOME on that original context.

MRC1 requires P3 and COMMIT before body chunks/EOS. It retains the native
requested decision: an ordinary committed rule remains a Deny RESULT, while a
permitted Off/Safe continuation is acknowledged separately as a LogOnly OUTCOME.
The unchanged canonical profile declares no Strict postcommit action, so Strict
configuration fails before readiness. Native response Reject has its dedicated
successful EOS/body-limit flag and native 403; a LogOnly OUTCOME is refused even
under Safe. Invalid confirmation consumes the transport. No physical abort is
inferred from a RESULT or connection close.

SIGTERM/SIGINT stop SPOP admission and drain within the configured grace.
Dropped socket futures clean active contexts before typed pending shutdown.
Frames, copied endpoint text and handles are wiped on drop. Registry admission,
expiry and P5/free remain Core-owned, including the actual refusal cause before
consumed handoff cleanup. Native callbacks are synchronous and not hard-preempted.

## Verification and remaining acceptance

Executable SDK tests use actual loopback TCP/private UDS and libModSecurity
3.0.19. They cover P1/P2/headers/identity, P3/P4 dependent on a P1 native TX
variable, Off/Safe/native limits, quota/expiry/recovery, partial frames, typed
cancel, signal cleanup and unsafe startup. Component tests exercise real kernel
credentials and deterministic partial ACK error/deadline/cancellation on the
production delivery future with the actual SDK. Original event links, one
cleanup and absence of invented HTTP-peer disconnects are checked. Independent
Common hash recomputation and real HAProxy HTTP action proof remain separate.

The retained `haproxy_spop_request` is explicitly a request-only diagnostic
compatibility entry. It does not activate this canonical companion profile.
Real Rust HTX callbacks, actual-host/C-peer qualification, full operational
CLI/config/default/worker compatibility, all host/protocol/version/differential/
fault/fuzz/mutation/load/reload checks and multicore/hard-hang isolation remain
required. A compiled native-library artifact does not establish an HTX filter.
