# Common connector-neutral layer

**Language:** English | [Deutsch](README.de.md)

## Response observations and rule metadata

`msconnector_transaction_contract.response_body_bytes` is a saturating
`uint64_t` observation. `msconnector_transaction_counter_add` preserves monotonic
counts at `UINT64_MAX` without adding a delivery limit. Request counters and
host allocation/storage limits retain their checked resource semantics.

Common source and binary consumers must rebuild against matching headers:
`msconnector_runtime_body_progress.bytes_seen`, `bytes_inspected` and
`bytes_retained` are also `uint64_t`. Existing JSON event byte fields already
support `uint64_t`. Native chunk-length APIs still use `size_t`; request
`SIZE_MAX` guards and allocation/storage checks remain active.

`msconnector_transaction_contract_supersede_response` retires only a healthy,
uncommitted direct P1/P2 owner after the host transfers response policy. It
preserves phase masks and the allow decision; it never claims P3/P4 execution.
Normal finish and cleanup remain strict for incomplete owners.

`msconnector_rule_id_extract_from_message` accepts the complete ordered native
Engine metadata record and its `\xHH` escapes. It clears the output for absent,
malformed or ambiguous records; bare `id`/`[id]` snippets in matched data are not
metadata. Callers must preserve the disruptive decision when correlation is
unknown; the native NGINX contract fails closed. The newer C logged-ID list has
no causal disruptive-rule attribute, so its first or last element is not a safe
substitute.


## Purpose and boundary

\`common/\` holds reusable, connector-neutral contracts and helpers shared by
adapter implementations. It can model request, response, transaction,
intervention, status, origin, logging, capability, and evidence shapes without
depending on an Apache, NGINX, HAProxy, Envoy, Traefik, or lighttpd SDK.

It is not a universal host adapter, an ABI for a server, or runtime proof.
Host lifecycle hooks, protocol framing, server configuration glue, and
client-visible enforcement remain in the appropriate connector tree. A
successful Common compile or contract check is not a production, CRS, complete
matrix, or runtime-verification claim.

## Structure and source of truth

| Path | Purpose | Source of truth / placement rule |
| --- | --- | --- |
| \`include/msconnector/\` | Public C-first neutral types and contracts | Headers define the shared interface shape. Keep only connector-neutral declarations here. |
| \`src/\` | Neutral C implementations | Add a \`.c\` implementation and its matching header-level contract together; see [src notes](src/README.md). |
| \`runtime/\` | Reusable local decision-service/runtime support | It must remain host-neutral and must not become a server hook implementation. |
| \`rules/\` | Checked-in targeted smoke rules | These are repository test inputs, not a statement of complete rule coverage. |
| \`scripts/\` | Local test/evidence helpers | Add portable helper code here only when it has no host SDK or system-path dependency. |
| \`tests/\` | Parent-local Common runtime checks | \`runtime_concurrency_bench.c\` and \`run-runtime-concurrency.sh\` drive real transactions with 1 to N threads; see \`make test-common-runtime-concurrency\`. \`runtime_companion_capacity_test.c\` and \`http_authorization_request_test.c\` are unit tests; see \`make test-common-unit\`. The same runner builds the connector decoder tests in \`connectors/traefik/tests/\` and \`connectors/haproxy/tests/\`; they live with their connectors because Common C sources must not include connector code. |
| \`docs/\` | Current Common boundary note | The [Common design note](docs/design.md) summarizes the current Common boundary; the [Common architecture](../docs/architecture.md) remains the current documentation index for boundaries and ownership. |

The checked-in headers and source are authoritative for the shared code
contract. The root [Makefile](../Makefile) is authoritative for validation
targets. Generated evidence and connector capabilities are not sources of
truth for the Common API.

## Where changes belong

Put a new neutral type in \`include/msconnector/\` and its implementation in
\`src/\` only when it can compile without a host SDK and has a clear
connector-neutral owner. Place a portable smoke/evidence helper in \`scripts/\`
or \`runtime/\`, with an associated test or check. Record design decisions in
\`docs/\` and the current architecture documentation.

Do not add Apache modules, NGINX directives, HAProxy SPOE/HTX processing,
Envoy filters, Traefik middleware, lighttpd module hooks, host build glue, or
server headers here. Do not commit runtime output, caches, external source
trees, download artifacts, secrets, or connector-local test cases.

## Variables and placeholders

The root Makefile owns these inputs. Their complete definitions and safety
rules are in the [variables reference](../docs/reference/variables.md).
The terminology for ownership, interventions, and lifecycle phases is in the
[glossary](../docs/reference/glossary.md).

| Name | Local meaning | Requiredness, format, and example |
| --- | --- | --- |
| \`MSCONNECTOR_C_STD\` | C language mode passed to Common helper compilation | Optional; repository default is \`c17\`. Use a supported profile such as \`c17\`, \`c23\`, or \`c2y\` only with the matching target and compiler support. |
| \`MSCONNECTOR_CFLAGS\` | Compiler flags for Common helpers | Optional; the repository default is \`-std=$(MSCONNECTOR_C_STD) -Wall -Wextra -Werror\`. \`$(MSCONNECTOR_C_STD)\` is Make syntax that expands the named Make variable; do not paste it into a shell as a literal. |
| \`MSCONNECTOR_COMPILER_ID\` | Compiler executable identifier used by standard detection | Optional; it defaults to the basename of \`CC\`. Supply an installed compiler name such as \`clang\` only when intentionally overriding detection. |
| \`BUILD_ROOT\` | Generated build/check workspace | Optional and derived by the root Makefile. An override must be an absolute writable path outside the checkout, for example \`/srv/modsecurity-work/build\`; it must not be a source or secret location. |
| \`<repository-root>\` | Documentation-only absolute checkout root | It names the checkout containing \`common/\` and \`Makefile\`; \`/srv/src/ModSecurity-conector\` is a portable example. Do not include the angle brackets in a command. |

None of these values is a secret. Do not introduce credentials, token values,
or user-specific paths into headers, source, test output, or documentation.

## Relevant targets

| Target | Purpose and outcome boundary |
| --- | --- |
| \`make check-common-helpers\` | Compiles and runs the isolated Common helper smoke with the selected C flags. Exit \`0\` only covers that check. |
| \`make check-common-sdk-contract\` | Verifies SDK-facing Common contract expectations without proving a host integration. |
| \`make check-common-security-contract\` | Checks Common security/data-flow constraints. It is not a penetration test. |
| \`make check-common-memory-safety\` | Runs the repository's focused memory-safety contract. It does not prove all runtime memory behavior. |
| \`make check-common-flow-integrity\` | Checks flow/ownership wiring at the contract level. |
| \`make check-directive-parity\` | Checks shared directive specification parity; connector-specific host parsing remains outside \`common/\`. |
| \`make test-common-runtime-concurrency\` | Builds the concurrency harness against the pinned libModSecurity (\`MODSECURITY_INCLUDE_DIR\`, \`MODSECURITY_LIB_DIR\`), reports throughput for 1 to \`THREADS\` threads, verifies the event hash chain and runs a ThreadSanitizer build. The output root (\`OUTPUT_ROOT\` or \`RUNNER_TEMP\`) must be absolute and outside the checkout. Throughput is reported, not asserted; it is not host or CRS performance evidence. The workflow \`common-runtime-concurrency.yml\` runs it weekly and on every pull request. |
| \`make test-common-unit\` | Builds the Common unit tests against the pinned libModSecurity (same variables as above) in a plain and an AddressSanitizer/UndefinedBehaviorSanitizer build. \`runtime_companion_capacity_test\` fills response companion registries to their pending and total limits through the public Runtime API: the defaults (64 and 128), configured limits including the maximum of 1024, and the \`response_companion_*\` runtime keys with their bounds. It checks both rejection counters and the warning line (review item B5). \`http_authorization_request_test\` runs 31 cases through the Common authorization request parser: request line, header syntax, body framing, URI override, duplicate security headers and Host (review item B10). \`traefik_engine_protocol_test\` (60 cases) checks the Traefik native engine protocol decoders: frame header, BEGIN, RESPONSE_HEADERS and OUTCOME. \`haproxy_spop_payload_test\` (77 cases) checks the SPOP varint, HELLO and NOTIFY decoders (review item B10). The same workflow runs these tests before the benchmark, weekly and on every pull request. CI builds with GCC; Clang's \`-Wconversion\` also reports enum-to-int sign changes in existing HAProxy sources, so the SPOP test needs GCC. |
| \`make lint\` | Includes these structural checks plus broader repository checks; it does not produce canonical runtime evidence. |

Use the [Common architecture](../docs/architecture.md),
[testing guide](../docs/testing-and-evidence.md), and
[evidence guide](../docs/testing-and-evidence.md) before treating any result as an
implementation or runtime claim.

## Trusted run identity

`msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id`
accepts one operator-owned run token of 1–128 ASCII characters from
`[A-Za-z0-9._:-]`. It rejects missing or invalid values before native P1 and
deep-copies the token before the first native callback. It supplies run-bound
phase-completion and actual cleanup events without populating
`transport_case_id` or `connection_id`. It provides no physical transport or
case proof. Never map an HTTP header or other untrusted request field into this
argument.

The existing `*_with_trusted_provenance` APIs retain their full contract:
run, transport-case and connection identifiers must all be nonempty valid
tokens, and connection reuse must be independently established by the adapter.
The ordinary begin APIs retain their previous behavior without run metadata.
