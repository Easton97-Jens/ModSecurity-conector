# Stock lighttpd traffic-owning sidecar

**Language:** English | [Deutsch](README.de.md)

This is the canonical full-lifecycle route for the named Stock lighttpd
solution. Its topology is deliberately small and closed:

```text
client -> Common Runtime sidecar -> private, unchanged Stock lighttpd backend
```

The sidecar creates the Common Runtime with connector ID `lighttpd` and exact
integration mode `stock-lighttpd-sidecar`. It owns P1–P4 directly: P1 after
request headers, P2 at request-body EOS, P3 before response commitment, and
P4 at response-body EOS. The direct Stock `mod_msconnector` module remains a
separate, exact P1/P3 compatibility translation (`stock-lighttpd`); do not
load it in this backend topology, or P1/P3 would be evaluated twice.

## Boundary and framing

The sidecar has no TLS, authentication, or public-listener layer. Both
`--listen` and `--upstream` must therefore be literal IPv4 loopback endpoints
of the form `127.0.0.1:<port>`; wildcard addresses, hostnames, IPv6, and
non-loopback upstreams are rejected at startup. A deployment that needs a
network, TLS, or shared trust boundary must terminate it outside this
component and retain an equivalent private traffic owner.

Only one HTTP/1.1 exchange is accepted per client connection. The sidecar
closes that connection after the exchange, so it has no cross-request state or
reuse correlation. A request body uses an optional `Content-Length` or
`Transfer-Encoding: chunked`. A final response uses its declared
`Content-Length`, `Transfer-Encoding: chunked`, or, when both are absent, a
close-delimited body ending at clean upstream EOF.
HEAD responses and statuses with no body retain their no-body semantics.
The Common `Content-Length` parser rejects signs, overflow, duplicates, and
invalid decimal values; ordinary surrounding header whitespace is accepted.
Ordinary HTTP/1.1 response reason phrases and `Connection: close`/
`keep-alive` are accepted; connection fields are stripped before forwarding.
Non-upgrade informational `1xx` responses are forwarded within the configured
bounds and never enter P3; only the following final response enters P3. A
`101` upgrade remains rejected.
Upgrades, TE, Trailer, Proxy-Connection, unknown Connection tokens, conflicting
lengths, malformed start lines, and oversized headers fail closed.

### Chunked transfer coding

Exactly one `Transfer-Encoding` field with the single coding `chunked` is
accepted in each direction. A `Content-Length` next to it, any other or
additional coding, and a second field fail closed: requests with `400` before
the upstream is contacted, upstream responses with `502` before the response is
committed. A `1xx` or `204` response with the coding is rejected as well.
The decoder runs incrementally on the fixed 2 KiB I/O buffer and enforces:

- a chunk-size line of at most 1024 bytes, CR included; extensions after `;`
  are discarded;
- hexadecimal sizes that fit `size_t`;
- CRLF line ends, without whitespace, bare LF, control, or non-ASCII bytes;
- an empty trailer section, because trailer fields would bypass header
  inspection.

A request body is decoded into the private spool. Disk admission grows one
reservation per exchange in filesystem blocks before the engine sees a block;
the aggregate `--spool-capacity-bytes` and `--spool-free-reserve-bytes`
budget therefore bounds chunked bodies exactly like declared lengths and fails
with `503`. A framing error answers `400`. Only after native P2 allows the
request does the sidecar replay the decoded body upstream with
`Content-Length` instead of the coding.

A chunked upstream response is decoded block by block, appended to P4, and
framed again as chunks towards the client. The sidecar writes the last chunk
only after P4 finished without a Strict abort, so a Strict abort, a framing
error, or an upstream EOF before the last chunk leaves the client with a
visibly incomplete message. HEAD and `304` responses keep the coding header
without a body.

Body inspection limits and their actions belong to libModSecurity. A declared
`Content-Length` alone does not create a second cumulative Common body limit
or an automatic 413 response. Request ingestion uses private spooling before
upstream replay; response handling uses one fixed bounded chunk at a time
instead of a complete response copy. Independent header/event, chunk/frame,
memory, disk-admission and timeout controls remain active; body bytes never
enter event JSONL. Native Reject retains its actual status and typed
`body_limit` cause; a technical resource failure remains a separate error.
See the [body-limit ownership contract](../../../docs/phase4-mode-budget.md).

## Failure and cleanup semantics

One absolute exchange deadline covers client reads, upstream connect/read/
write, and client output. All worker sockets remain nonblocking; `poll()` and
deadline-aware I/O handle EAGAIN/EWOULDBLOCK/EINTR, so a non-reading peer
cannot keep a worker in `send()` beyond that deadline. Engine timeout,
connector error, protocol error, client cancel, and upstream disconnect use
their distinct shared terminal error classes. When a failure response reaches
the client, the Common Runtime records that actual HTTP host action; when it
cannot reach the client, it records a connection abort instead.

While waiting for the upstream connection or response, the sidecar also
observes client socket errors. A confirmed client reset stops the exchange
and closes the upstream without waiting for the exchange deadline; it retains
the client-cancel classification. A client that only shuts down its request
direction may continue receiving the complete response. Cancellation itself
does not establish response EOS or trigger P4 completion.

The sidecar maps and writes response headers before the body. It then reads one
bounded response chunk, appends that chunk once to Common/libModSecurity, and
writes it to the client before reading another chunk. It calls the P4 finish
operation exactly once at response EOS. For a close-delimited response, only
clean upstream EOF establishes EOS; timeout and socket errors remain failures.
The sidecar preserves the absence of `Content-Length`, forwards bounded body
chunks, and closes the client connection after the exchange. Because all
received bytes may precede the EOF-triggered P4 decision, Strict cannot retract
those bytes. A genuine P4 rule intervention can
therefore be late: after a committed prefix and healthy P4 completion, Safe
records `log_only` and continues even if only its optional event logging fails;
native audit and cleanup remain required. Native Reject and technical failures
are excluded. Strict shuts down the client connection even when its event sink
fails, rather than attempting a retroactive HTTP deny or redirect. The
[shared transaction contract](../../../common/docs/transaction-phase-contract.md#optional-late-safe-rule-events)
defines this narrow exception. The Runtime marks response commitment only after
response headers were actually written, and records body start only after bytes
were sent.

The sidecar serves up to 128 connections at the same time, one detached exchange
worker each. `--max-connections N` sets another limit from 1 to 1024. A further
simultaneous client receives 503 without creating transaction state, unless a
slow client can yield its place. Every worker owns one transaction, terminalizes
it, destroys it, and decrements the active count before process shutdown can
destroy the shared Runtime. In `safe` and `strict` each connection can hold up to
64 KiB of a response, which is 8 MiB for 128 connections.

Only while all workers are busy, the sidecar disconnects the client that is
furthest behind a rate of 16 bytes per millisecond, once it is behind by at
least one second of waiting. This applies to request headers, request bodies,
and responses that the client does not read; time spent on the upstream or the
engine does not count. The disconnected exchange ends as after any client
disconnect, and the new client waits at most 100 ms for the place. A slow
client therefore blocks others for about one second instead of the whole
exchange deadline. This does not replace a connection limit: clients that
reconnect at once or stay above the rate can still use up all workers. Limit
connections per client and buffer requests in the component in front of the
sidecar.

## Build and local component test

Use the normal external build root and the same libModSecurity installation as
the other C connectors:

```sh
export MODSECURITY_INCLUDE_DIR=/absolute/path/to/include
export MODSECURITY_LIB_DIR=/absolute/path/to/lib
export BUILD_ROOT=/var/tmp/ModSecurity-conector-build
make -C connectors/lighttpd build-lighttpd-stock-sidecar
make -C connectors/lighttpd self-test-lighttpd-stock-sidecar
```

The self-test compiles/runs the real C sidecar on loopback with a fake private
upstream. It covers P1–P4 allow/block paths, multi-chunk P2/P4, response EOS,
native inspection limits, header/resource guards, chunked and unsafe framing, timeout,
client cancel, bounded parallelism, connection reuse, and non-reading-client deadline cleanup. It is
sidecar component evidence, not a claim that an unmodified Stock lighttpd
process has native body hooks.

The pinned Test Framework builds `runtime-begin-smoke` in external test output.
It verifies the exact Common profile and streaming P2/P4 configuration against
a real runtime configuration. It is not part of the product build or deployment.

## Real Stock-host evidence attestation

`build-lighttpd-stock-sidecar` writes
the closed schema-2 `stock-sidecar-artifact.manifest` beside the product sidecar.
It records the Parent revision, C17 mode, exact product binary and library
hashes, and the bounded Common/
runtime build-input hash. That hash includes stable repository-relative names
and content digests for every direct Sidecar/Common compile input, including
the private runtime, registry, and header-validation headers. The manifest is
build metadata only: because it is written with the selected artifact, it is
not an independent authenticity claim.

The Framework separately emits a schema-1 `stock-sidecar-test-artifact.manifest`
that binds the product-manifest digest, Framework revision, smoke source and
smoke binary. The real-backend Make entrypoint builds this test artifact and
passes its explicit path as `STOCK_SIDECAR_TEST_MANIFEST`; it verifies both
manifests before running. Direct Framework callers must supply that path too.
Rebuild old schema-1 product manifests instead of mixing the two ownership
domains. Neither manifest replaces the independent operator attestation below.

To prepare review material for an independent operator, first provision the
unchanged Stock lighttpd 1.4.85 binary and its module directory under an
external private build root. With the explicit SDK paths from the build section
above, run:

```sh
make -C connectors/lighttpd ON_DEMAND_TESTS=1 \
  STOCK_LIGHTTPD_BIN=/absolute/path/to/stock-lighttpd \
  STOCK_LIGHTTPD_MODULE_DIR=/absolute/path/to/stock-modules \
  STOCK_REVIEW_OUTPUT_ROOT=/var/tmp/ModSecurity-conector-runs/stock-review-unique/stock-review \
  prepare-lighttpd-stock-artifact-review
```

The output root must be new, absolute, external to both source checkouts and
named `stock-review` below an existing private parent. Choose a new private
parent for a retry. The target builds the Sidecar and the
Framework runtime-begin smoke, then checks the exact clean Parent/Framework
pair, Stock host provenance, both manifests, source/SDK digests and artifact
paths. It writes review JSON, checksums and operator instructions. It does not
provision or start Stock lighttpd and does not issue the `key=value` attestation.
The independently reviewed attestation remains required by the official real
backend target below. A review package from an older Parent or Framework head
must be regenerated for the newly selected pair.

The real backend target therefore additionally requires
`STOCK_SIDECAR_ARTIFACT_ATTESTATION` to name an operator-supplied, regular,
non-symlink, non-group/world-writable file outside the selected Stock build,
Sidecar, and runtime roots. It has this exact key/value tuple (all digests are
lowercase SHA-256):

```text
schema_version=1
attestation_kind=operator_expected_artifact_tuple
connector_id=lighttpd
integration_mode=stock-lighttpd-sidecar
parent_commit_sha=<40-or-64-hex-parent-revision>
parent_source_tree_state=<clean-or-dirty>
lighttpd_version=<selected-version>
lighttpd_source_sha256=<selected-source-digest>
stock_lighttpd_binary_sha256=<host-binary-digest>
stock_lighttpd_mod_accesslog_sha256=<loaded-module-digest>
stock_lighttpd_staticfile_linkage=builtin
sidecar_binary_sha256=<sidecar-digest>
sidecar_source_inputs_sha256=<bounded-build-input-digest>
sidecar_modsecurity_library_sha256=<linked-library-digest>
sidecar_c_standard=c17
```

The selected contract build has `mod_staticfile` linked into the exact host
executable, while `mod_accesslog.so` is the dynamically loaded module. The
harness verifies the exported `mod_staticfile_plugin_init` symbol in the
attested executable and verifies the exact regular, non-writable dynamic
module digest. It rejects aliases and writable non-sticky ancestry for every
selected artifact path, then rechecks the launch binary/module and attestation
digests immediately before it starts either process. It verifies every tuple
value before it runs `lighttpd -v` and copies only bounded identity metadata
and hashes into the payload-free verified receipt. A missing, malformed,
writable, aliased, in-tree, or mismatched tuple fails closed. The
operator-supplied tuple makes the local trust boundary explicit; it is not a
cryptographic defense against a same-UID actor that controls both artifacts
and the operator input.

The shipped argv records select separate disk-backed private directories under
`/var/lib/msconnector/lighttpd-stock/{all,off,safe,strict}`. Launch a profile as the
service UID using `python3 connectors/lighttpd/launch_stock_sidecar.py --profile safe`.
The launcher accepts only `all`, `off`, `safe` and `strict`, reads their fixed
repository argv records, and executes the installed native component at
`/usr/libexec/msconnector/lighttpd-stock-sidecar`. Arbitrary executable paths,
argv-file paths and extra options are unsupported. It validates ownership,
permissions and native artifact type, then executes through a pinned descriptor. The launcher provisions missing
spool directories and rejects unsafe existing paths without changing their
permissions. Configuration parents such as `/etc/lighttpd` may remain 0755;
spool directories must be effective-UID-owned 0700. `--install-root` relocates
the fixed component path and absolute config/spool paths for staged installations;
external builds must be staged at that fixed component path. Runtime config contents
still need installation-specific rules and event paths.

`--spool-capacity-bytes` defaults to 268435456 (256 MiB) aggregate outstanding
spool reservations per process, rounded to filesystem blocks.
`--spool-free-reserve-bytes` defaults to 67108864 (64 MiB) unprivileged available
free space. These are technical disk admission capacities, independent of native
WAF body policy. After P1 allows, admission checks the pinned filesystem,
preallocates the complete declared request with `posix_fallocate`, and rechecks
the free-space floor before any native body append. Failure returns 503 and a
connector resource error, never a WAF BODY_LIMIT event. There is no sparse-file
fallback. Reservations remain held until the descriptor closes on every exit,
including replay, cancellation and receipt failure. A directory lifetime lock
rejects a second sidecar process using the same directory. Deadline checks before
and after allocation do not make synchronous regular-file calls cancellable.

An administrator must provision root-owned non-writable ancestors before an
unprivileged service can use `/var/lib`: for example,
`install -d -o root -g root -m 0755 /var/lib/msconnector /var/lib/msconnector/lighttpd-stock`,
then `install -d -o SERVICE_UID -g SERVICE_GID -m 0700 /var/lib/msconnector/lighttpd-stock/safe`
(and the other selected profiles). These commands describe initial provisioning;
do not use them to repair existing unsafe paths implicitly. The launcher can
create missing children only where its effective UID has directory write
permission; it validates administrator-provisioned paths without elevation.
