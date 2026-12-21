# Repository concept

**Language:** English | [Deutsch](repository-concept.de.md)

This page defines the target architecture and preserves dated assessment
observations. Historical run labels and the test-placement inventory below
are not a live status dashboard or the current default test selection. For
the current build and tests, read [Testing and evidence](testing-and-evidence.md)
and the [build guide](build/README.md).

**Rust migration.** The product is being rewritten in Rust. The concept on
this page (product vision, boundaries, lifecycle, ownership, profiles,
configuration semantics, security model) is the target of that rewrite and
applies unchanged. Implementation names map as follows: the role of `common/`
passes to the crate `modsecurity-core`; `common/` keeps only the C units that
are not fully ported yet, as templates. The libModSecurity binding is the
crate `modsecurity-rs`. Each host connector becomes a crate under
`modsecurity-connectors/`, with the former C/Go connector in
`connectors/<name>/` as its template. Where this page names C or Go details
(APR pools, CGo slices, header files), it describes those templates. The
[architecture](architecture.md) describes the current state.

## Authority, scope, and claim discipline

This document is the binding target concept for the product monorepo. It
defines how the six connector products, their ten logical connector profiles,
the shared product contract, and the independent test Framework fit together.
It supplements, rather than replaces, the current-state
[architecture](architecture.md), the connector guides, configuration
references, and evidence reports. When those sources conflict, compare the
relevant code, tests, current evidence, and accepted decisions; make the
conflict visible rather than silently choosing a claim.

The concept covers Apache, NGINX, HAProxy, Envoy, Traefik, and lighttpd. Their
six host integrations carry ten separately assessed logical profiles as named
by the shared transaction and phase contract. It is not a production-readiness,
production-hardening, CRS-completeness, complete HTTP/2/HTTP/3,
complete-matrix, or strict-post-commit-enforcement claim.

### Claim labels

Use the following labels in this document and in future decisions. A label
describes the strength and scope of the cited repository evidence; it never
widens a claim beyond that evidence.

| Label | Meaning | Prohibited inference |
| --- | --- | --- |
| `verified` | Directly established by inspected source/contract material or by an explicitly scoped canonical evidence record with a profile and run ID. | Production readiness or coverage outside the cited scope. |
| `documented_not_runtime_verified` | Documented by prose, configuration, metadata, or a generated/informational record without matching current runtime proof for the stated behavior. | Treating a capability declaration, build, or configuration load as PASS. |
| `compatibility_only` | Retained alternate or historical route whose semantics and evidence do not substitute for the selected route. | Relabeling it as selected-route P1--P4 evidence. |
| `unknown` | The inspected repository material does not establish the fact or the current promotion state. | Guessing host behavior, ownership, or readiness. |
| `out_of_scope` | Deliberately outside the selected host-family HTTP/1.1 core, one named logical profile, or this documentation change. | Calling it unsupported, implemented, or verified without separate work. |

### Source hierarchy and evidence boundary

| Source class | Authority for this concept | Current status |
| --- | --- | --- |
| Product source, checked-in contracts, and focused tests | Implementation ownership, lifecycle invariants, and build/contract behavior. | `verified` for the cited source contract; not runtime proof by itself. |
| Current architecture and connector guides | Current selected route and documented boundary. | `verified` as documentation structure; runtime claims still require run evidence. |
| `make test-rust` and the `test-rust` workflow | Current test evidence of the Rust workspace. No host connector is functional yet, so every connector runtime status is `NOT EXECUTED`. | `verified` for the tested crates only; never a host runtime or production claim. |
| `connectors/*/capabilities.json` and generated capability catalogs | Capability and source-boundary declarations. | `documented_not_runtime_verified`; never a runtime promotion on their own. |
| `reports/testing/generated/` | Generator-managed report snapshots. | `unknown` for current promotion when report freshness says `stale`, `skipped`, or `skipped_stale_input`. |
| `.codex/context/` and local `AGENTS.md` | Local work assistance and Codex instructions. | `out_of_scope` as a versioned product source; they do not replace this concept. |

## Product vision and explicit non-goals

The repository is one product monorepo for libmodsecurity-based connector
products. It solves the shared product problem of applying a common
ModSecurity transaction contract to six different HTTP server or proxy host
APIs, while keeping host-specific hooks, filters, services, middleware,
configuration, build, packaging, installation, and client-visible actions
with the appropriate adapter. A host family can expose more than one logical
profile; companion and observer routes remain separate from their direct host
route in both source and evidence claims.

libmodsecurity supplies the rule engine and transaction-facing operations. It
does not supply an Apache module, NGINX module, HAProxy filter, Envoy external
processor, Traefik middleware, or lighttpd module for this repository. The
connector crates and the connector-neutral core (`modsecurity-core`) map
bounded host data to the engine and map an engine request for intervention back
to a host action.

The Framework submodule owns the entire test implementation, including connector-specific tests, fixtures, native programs, test adapters, provisioning, selection, orchestration, evidence tooling and reports. The Parent owns productive code, configuration, build and delivery plus small pinned-Framework entrypoints. Product event producers remain productive code; test capture and normalization belong to Framework.

This repository is not a second general-purpose test platform, a replacement
for libmodsecurity, a universal host ABI, a place for generated runtime output,
or a guarantee that every host, protocol, rule set, configuration, or late
intervention mode is supported in production.

## Monorepo boundary and change routing

The boundary is intentionally simple:

```text
Parent repository:
How is the product built and attached to the selected host?

Framework repository:
How is the product checked for correct, secure, and consistent behavior?
```

| Boundary | Owner and contents | Does not own | Change destination |
| --- | --- | --- | --- |
| Parent repository | Rust workspace (`modsecurity-rs`, `modsecurity-core`, `modsecurity-connectors/`), the C templates in `common/` and `connectors/`, product build/configuration/dependencies, installation, packaging, deployment and small pinned-Framework Make/CI entrypoints. | Tests, fixtures, test harnesses, inventory, evidence processing or test-report generators. | This repository. |
| `modules/ModSecurity-test-Framework` | All tests and test infrastructure, including connector-specific cases/adapters, native/Go/compile tests, fixtures, provisioning, selection, execution, validation and reports. | Product implementation, productive host configuration or promotion without observed evidence. | Independent Framework repository and Change Record. |
| External host and ModSecurity sources | Pinned or selected upstream host/engine inputs, licenses, provenance, and external runtime dependencies. | Parent product source ownership unless imported with explicit attribution. | The relevant external source process and parent provenance records. |
| External build, cache, runtime, log, and evidence roots | Invocation-local outputs selected by documented variables such as `BUILD_ROOT`, `EVIDENCE_ROOT`, and `VERIFIED_RUN_ROOT`. | Versioned source, secrets, or durable product documentation. | Outside either checkout. |
| Generated reports and inventories | Generator-owned output under paths such as `reports/testing/generated/`. | Manual corrections or new runtime results. | Their generator/source contract, never a hand edit. |
| Manually maintained documentation and Change Records | Bilingual product guidance, decisions, current report summaries, and traceability. | Raw payloads, secrets, or a substitute for generated evidence. | This repository with English/German companions. |

Put a connector-neutral product rule in `modsecurity-core` only when it can
compile and operate without a host SDK and without a direct libModSecurity
binding. Put a host API action, host object lifetime, host-config parser,
build/packaging behavior, host-specific runtime seam, or the `Ops`
implementation over `modsecurity-rs` in the host's crate under
`modsecurity-connectors/`. Put a reusable case, normalizer, runner, or schema in
the Framework. All tests of product build, configuration, artifacts, paths, security and adapter behavior belong to Framework; Parent keeps the productive contracts and small pinned entrypoints.

## Component and dependency model

The target is one shared product contract with host-specific adapters, not six
independent products that merely share a name.

```text
                         +-------------------------------+
                         | modsecurity-core              |
                         | neutral types, lifecycle,     |
                         | limits, decisions, redaction  |
                         +---------------+---------------+
                                         ^
                                         |
        +----------------+---------------+---------------+----------------+
        |                |               |               |                |
      apache           nginx          haproxy      engvoyext_proc        ...
   (crates under modsecurity-connectors/; each implements Ops over modsecurity-rs)
        |                |               |               |                |
        +----------------+---------------+---------------+----------------+
                         |                               |
              selected host API / service      modsecurity-rs -> libModSecurity

 Parent product build, configuration, and productive event producers
                                         |
                                         v
 Framework all tests/adapters, capture, normalization, validation, and reports
```

The `connectors/<name>/` rows describe the template connectors. Each Rust
crate under `modsecurity-connectors/` takes over the same responsibility and
forbidden coupling, with `modsecurity-core` in place of `common/` and
`modsecurity-rs` in place of the direct libmodsecurity calls.

| Component | Responsibility | Allowed dependencies | Forbidden coupling |
| --- | --- | --- | --- |
| `modsecurity-core` | Host-neutral contracts, runtime support, lifecycle phases, limits, decision/event shapes, logging/redaction, mapper contracts, and the engine wrapper over the `Ops` trait. | The Rust standard library and `log`. | Host SDK objects, host hooks, filter registration, host buffer ownership, host-specific late action, or a direct libModSecurity binding. |
| `modsecurity-rs` | Safe binding to libModSecurity 3.0.18 or newer, with a pure-Rust mock backend for tests. | libModSecurity. | Host or connector logic. |
| `modsecurity-connectors/<name>` | One host integration: hooks/filters/services/middleware, host mapping and configuration, actions, build/packaging inputs, and the `Ops` implementation over `modsecurity-rs`. | `modsecurity-core`, `modsecurity-rs`, the selected host API. | Other hosts' API assumptions or a duplicated shared contract. |
| `common/` | C templates of the units that are not fully ported yet. | None; they are not built. | Use as a build input. |
| `connectors/apache/` | Apache module, APR/request-pool handling, hooks/filters, Apache configuration, APXS build, packaging/install inputs, and Apache seam. | `common/`, libmodsecurity, Apache/APR APIs, parent build/configuration. | NGINX/HAProxy/Envoy/Traefik/lighttpd API assumptions or a duplicated shared contract. |
| `connectors/nginx/` | NGINX HTTP module, request/location configuration, filter/access wiring, NGINX pools, build and install inputs. | `common/`, libmodsecurity, NGINX APIs, parent build/configuration. | Apache expression semantics, other host SDKs, or retained host buffers in Common. |
| `connectors/haproxy/` | Native HTX overlay/filter, HAProxy mapping, configuration, build/harness seam, and separated historical SPOP material. | `common/`, libmodsecurity, HAProxy HTX APIs, parent build/configuration. | Treating `spoe-spop-agent` as the native HTX product route. |
| `connectors/envoy/` | Envoy `ext_proc` service, protocol mapping, generated host configuration material, build/harness seam, and `ext_authz` compatibility material. | `common/`, libmodsecurity, Envoy/gRPC/Go interfaces, parent build/configuration. | Treating `ext_authz` as `ext_proc` response-phase evidence. |
| `connectors/traefik/` | Native middleware, local UDS engine-service client/server boundary, Traefik configuration/build seam, and `forwardAuth` compatibility material. | `common/`, libmodsecurity, Go and Traefik plugin interfaces, parent build/configuration. | Treating `forwardAuth` as native middleware response-phase evidence. |
| `connectors/lighttpd/` | Canonical Stock traffic-owning sidecar, separate patched native lighttpd module/mapper boundary, configuration/build seam, and retained native-Stock/legacy compatibility material. | `common/`, libmodsecurity, selected lighttpd APIs, parent build/configuration. | Treating Stock-sidecar and patched-native evidence as interchangeable, or treating the native Stock translation as a fallback. |
| `ci/` | Product maintenance/build/delivery support and small authenticated Framework entrypoints. | Test orchestration, fixtures, collectors or test validators. | Product code and exact pinned Framework interfaces. |
| Framework `connector_suite/` | Former Parent tests, test infrastructure, inventory and connector-specific adapters. | Product runtime dependencies. | Explicit `TEST_ROOT`, `CONNECTOR_ROOT`, revision, profile and external output roots. |
| `reports/` | Current manually maintained reports, Change Records, generated report locations, and source-backed inventories. | Source contracts and Framework generators. | Manual modification of generated outputs or storage of raw payloads/secrets. |
| Framework submodule | Complete test scope and infrastructure, including host-specific test mechanisms. | Parent productive code/build/delivery. | Explicit product inputs and independently validated evidence. |

## Connector contract and finished product

Every `connectors/<name>/` directory is the host-specific product adapter. It
must adapt shared rules; it must not independently reinvent shared lifecycle,
limit, decision, logging/redaction, error, or ownership semantics. Source,
build, configuration, packaging, installation, documentation, and a
Framework-facing execution seam together define the product for that host.

| Finished-product requirement | Required meaning | Evidence boundary |
| --- | --- | --- |
| Reproducible build | A documented target can build the selected connector with its declared inputs. | A build is not host traffic evidence. |
| Documented dependencies | Host, libmodsecurity, toolchain, and external roots are named without secret or workstation assumptions. | Discovery is not a runtime result. |
| Documented installation and packaging | The host-specific load/install path is explicit. | Installation text is not an installed-host assertion. |
| Versioned configuration | Selected host and Common/engine inputs are versioned and referenced. | A configuration file is not a capability result. |
| Complete host attachment | The selected host integration has its hooks, filter/service/middleware, mapper, and action path. | Source presence is not a lifecycle PASS. |
| P1--P4 lifecycle in supported scope | The host maps only the documented phase scope and EOS/commit boundaries. | Scope excludes unselected protocol or strict behavior. |
| Ownership and cleanup | Resource owners, borrowed data, error paths, and one-time finish/destroy rules are documented. | A static rule is not resilience evidence. |
| Defined intervention and errors | Requested engine action and actual host action/error mapping are distinguishable. | An engine decision does not prove a client-visible action. |
| English and German documentation | Reader-facing product guidance has complete paired versions. | Structural parity alone does not prove semantic behavior. |
| Framework integration | The connector supplies an adapter seam and artifacts consumable by the Framework. | A Framework starter or generated report is not host promotion. |
| Test and evidence path | Build/configuration/smoke/lifecycle/evidence targets and result boundaries are documented. | One layer does not promote another. |
| No unsupported readiness claim | Known evidence limits and `NOT EXECUTED` work remain visible. | No connector becomes production ready by declaration. |

## Actual data flow and lifecycle

The following is the actual shared shape evidenced by the Common runtime,
connector guides, and selected-run contract. A host can use a hook, filter,
service, or middleware, but it may not bypass the ownership and phase rules.

```text
Client
  -> selected Host or Proxy
  -> Connector hook, filter, service, or middleware
  -> Host mapper
  -> Common Runtime and/or libmodsecurity
  -> requested decision and host intervention or forwarding
  -> logging and cleanup
  -> invocation-local raw evidence
  -> Framework normalization
  -> validation and reports
```

The Common runtime owns its engine, rules, configuration strings, and internal
transaction metadata. It borrows a mapped request/response or body chunk only
for the corresponding call. The host owns its objects, buffers, wire behavior,
and committed-response semantics.

| Step | Data consumed and committed boundary | One-time rule | Result boundary |
| --- | --- | --- | --- |
| P1 | Connection metadata, URI, and request headers before an eligible request action. | Process connection/URI/headers once per transaction; do not reuse a completed request context. | A pre-request decision can be host-actionable only before that host commits the relevant response. |
| P2 | Bounded request-body chunks; the phase finishes at the selected request EOS. | Chunks may repeat; `finish_request_body` is exactly once and no append follows it. | A selected P2 result does not prove general host streaming or forwarding behavior. |
| P3 | Response status and headers before or at the host's header-commit boundary. | Process response headers once before P4. | A requested action is only client-visible when the host can still change the response. |
| P4 | Bounded response-body chunks after P3; the phase finishes at selected response EOS. Apache appends each data bucket once and immediately passes the normalized pre-EOS prefix to the next filter; only the terminal EOS fragment waits for P4 finish. | Chunks may repeat; <code>finish_response_body</code> or unobserved completion is exactly once and no append follows it. Apache forwards or discards the terminal EOS fragment exactly once after that finish. | Post-commit action is host-specific; Safe records a conservative actual result rather than rewriting a committed response. Apache treats a successful next-filter pass as commitment, so an EOS-only result after a prefix follows the shared late-action rule. |
| Logging and cleanup | Final transaction state, bounded metadata, actual host action, and artifact provenance. | `finish` freezes the Common flow; destroy is idempotent at the ownership boundary. | Logs/events are payload-safe scoped artifacts, not a general runtime guarantee. |

| Host distinction | Selected documented behavior | Status |
| --- | --- | --- |
| Apache | Request/output filters borrow APR buckets; P2 finishes at EOS; P4 appends each data bucket once, preserves pre-EOS metadata, and passes that prefix to the next filter. The terminal EOS fragment alone performs the one P4 finish. <code>r-&gt;sent_bodyct</code>/<code>eos_sent</code> are not commit proof for this filter. | <code>implemented</code> source contract and focused wiring test; current native-host evidence is pending. |
| NGINX | The host first supplies the request body; the connector iterates it, so P2 is not end-to-end request streaming. Response chains use filter/EOS handling. | `verified` source contract; do not claim request streaming. |
| HAProxy | Native HTX forwards current blocks and finalizes at HTTP end. The separate <code>haproxy-spoe-spop</code> logical profile maps P1/P2 through SPOP and P3/P4 through its mandatory native-HTX response companion. | `verified` source contract; raw SPOP alone is not response-phase evidence. |
| Envoy | <code>ext_proc</code> maps a streamed gRPC exchange; request/response EOS or trailers close the relevant phase. The separate <code>envoy-ext-authz</code> profile couples request-only ext_authz to its mandatory response observer. | `verified` source contract; direct ext_authz alone is not ext_proc or response-phase evidence. |
| Traefik | Native middleware and its local UDS engine service maintain a per-request transaction; response-writer commitment limits late action. The separate <code>traefik-forwardauth</code> profile couples request-only forwardAuth to its mandatory response observer. | `verified` source contract; direct forwardAuth alone is not native-middleware or response-phase evidence. |
| lighttpd | Canonical <code>lighttpd-stock</code> is a traffic-owning sidecar with one bounded HTTP/1.1 exchange; <code>lighttpd-patched</code> is a separate native path whose hooks receive borrowed identity entity ranges and one EOS. | Stock-sidecar source/component evidence is not native Stock-module host evidence; patched-native evidence is separate; broad fault tolerance is <code>out_of_scope</code>. |

No selected-core run is on record for the current sources. The run of
2026-07-12 was removed from `reports/current/` as stale; it remains in the Git
history. A new run must pass
`make check-six-connector-core-completion` and record its evidence revision
before any runtime label is promoted. The selected core stays limited to the
listed HTTP/1.1 paths and cases. It does not assert per-chunk P4 decisions,
HTTP/2/HTTP/3, CRS, a complete catalog, strict post-commit enforcement, or
production readiness.

## Ownership and cleanup invariants

Ownership is a product contract. A connector must release every resource on
success, terminal intervention, parser failure, host cancellation, and startup
failure without retaining a host pointer past its valid callback.

| Resource | Owner | Borrower or consumer | Required cleanup invariant |
| --- | --- | --- | --- |
| Host request/response object | Selected host | Connector mapper and Common call boundary | Never retain the host object in `common/`; release it by the host's lifecycle. |
| Apache APR pools, request context, and brigades | Apache/request pool | Apache adapter during hook/filter execution | Allocate request-lifetime state in the request pool; normalize at first EOS, pass pre-EOS data/metadata to the next filter immediately, and release or discard only the terminal EOS fragment after the one P4 finish. Release the transaction at request cleanup. |
| NGINX request pool, location configuration, and chains | NGINX | NGINX adapter and Common call boundary | Store request context/redirect copy in `r->pool`; do not retain chain-buffer pointers after the filter call; clean transaction with request pool cleanup. |
| HAProxy HTX blocks and filter context | HAProxy owns HTX; filter owns its own context/snapshots | HTX adapter and Common call boundary | Borrow only current HTX data; free transaction and bounded snapshots on detach, reset, reply, and error. |
| ModSecurity/Common transaction | Common runtime transaction object and native engine transaction | Connector invokes phase APIs | Finish only after required EOS state, then destroy exactly once; cleanup native transaction even on an error path. |
| Engine/runtime, rules, and runtime configuration strings | `common/` runtime | Connector setup/shutdown | Create once for the configured owner scope; close event file, engine, rules, and copied configuration during runtime destroy. |
| Intervention and redirect URL | Host adapter owns host materialization; Common decision only carries bounded data | Host action mapper | Copy redirect/location into the host-owned request lifetime before use; do not retain caller-owned URL pointers. |
| Request/response body buffers | Host | Common append call | Pass bounded views/copies only for the call and track counters/truncation. A connector must not retain a cross-callback full response buffer. Apache holds only its terminal EOS fragment during that filter invocation, not a full response across callbacks. |
| Go request state and CGo slices | Envoy/Traefik service or middleware request scope | Common/libmodsecurity bridge | Copy transient Go slice data for a CGo call when needed; remove stream/request map state and finish/destroy transaction on EOF, error, or normal completion. |
| UDS listener, connection, and service session | Traefik native service process | Middleware and per-request protocol | Restrict socket permissions and locality; close connection/session and server-side transaction on normal finish, client EOF, protocol error, or startup failure. |
| Raw evidence and logs | Invocation-selected external evidence/log root | Parent producer and Framework consumer | Keep payload-free, scoped by connector/profile/run ID, redact secrets, and do not commit runtime outputs. |

The Common API rejects body append after finalization, response body work before
response headers, duplicate host-action recording, and transaction finish with
an unfinished selected streaming/EOS phase. Those are `verified` source
invariants. A connector must preserve them even where its host callback model
differs.

## Connector profile crosswalk

The direct route, any separate composite profile, and their evidence are
separate columns on purpose. Do not infer selected-route support from an
alternate profile or stale capability manifest.

| Connector | Direct product path | Separate composite or compatibility path | Host integration and engine boundary | Supported phase scope and boundary | Runtime/evidence status | Known boundary | Build, check, smoke, and lifecycle targets |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Apache | `native-httpd-module` | No separate named alternate route is selected; the deprecated legacy MIME directive is not a gate-bypass route. | Native httpd module with Common/libmodsecurity mapping. | P1--P4; P4 forwards each bounded pre-EOS prefix and finishes once at EOS. | Source/wiring evidence is current; native-host runtime evidence is pending. | An EOS-only P4 action after a forwarded prefix is late: Safe records log-only and Strict uses the recorded abort path, neither is promoted to client-visible runtime evidence. H1/H2 runner existence is not evidence. | `build-apache`, `check-config-apache`, `start-smoke-apache`, `runtime-smoke-apache`, `full-lifecycle-apache`, `evidence-check-apache` |
| NGINX | `native-nginx-http-module` | No separate named alternate route is selected; Apache syntax is not compatible. | Native NGINX HTTP module with Common/libmodsecurity mapping. | P1--P4; host-prepared P2 body and filter/EOS P4. | Current report says `PASS`; it is `documented_not_runtime_verified` here, as are capability declarations. | Request body is not end-to-end streamed by the selected adapter; strict/protocol claims remain separate. | `build-nginx`, `check-config-nginx`, `start-smoke-nginx`, `runtime-smoke-nginx`, `full-lifecycle-nginx`, `evidence-check-nginx` |
| HAProxy | `native-htx-filter` / `haproxy-htx` | <code>haproxy-spoe-spop</code> is a separate logical companion profile; raw <code>spoe-spop-agent</code> alone is request-only. | Native HTX filter and Common/libmodsecurity mapping; the companion owns the response boundary for its logical profile. | Direct P1--P4 on HTX/EOS; companion P3/P4 require their own evidence. | Current report says `PASS`; it is `documented_not_runtime_verified`; each logical-profile capability remains separately bounded. | Safe P4 is `log_only`; strict post-commit action is `not_attempted` in the selected guide. | `build-haproxy`, `check-config-haproxy`, `start-smoke-haproxy`, `runtime-smoke-haproxy`, `full-lifecycle-haproxy-htx`, `evidence-check-haproxy` |
| Envoy | `ext_proc` / `envoy-ext-proc` | <code>envoy-ext-authz</code> is a separate ext_authz-plus-response-observer logical profile; direct <code>http-ext-authz-service</code> is request-only. | Streamed Envoy external processor maps gRPC messages to Common/libmodsecurity; the observer provides the companion response boundary. | Direct P1--P4 through selected stream/EOS; ext_authz response phases require companion evidence. | Current report says `PASS`; it is `documented_not_runtime_verified`; each logical-profile capability remains separately bounded. | Strict reset/cancellation is not established by a service decision alone. | `build-envoy`, `check-config-envoy`, `start-smoke-envoy`, `runtime-smoke-envoy`, `full-lifecycle-envoy-ext-proc`, `evidence-check-envoy` |
| Traefik | `native-middleware` / `traefik-native-uds` | <code>traefik-forwardauth</code> is a separate forwardAuth-plus-response-observer logical profile; direct <code>http-forwardauth-service</code> is request-only. | Native Go middleware communicates with a private UDS Common/libmodsecurity engine service; the observer provides the companion response boundary. | Direct P1--P4 with response-writer/EOS boundary; forwardAuth response phases require companion evidence. | Current report says `PASS`; it is `documented_not_runtime_verified`; each logical-profile capability remains separately bounded. | Safe P4 is `log_only`; native strict abort remains separate evidence work. | `build-traefik`, `check-config-traefik`, `start-smoke-traefik`, `runtime-smoke-traefik`, `full-lifecycle-traefik-native`, `evidence-check-traefik` |
| lighttpd | Canonical Stock <code>lighttpd-stock</code> / <code>stock-lighttpd-sidecar</code>; separate <code>lighttpd-patched</code> / <code>patched-native-lighttpd</code>. | Native <code>stock-lighttpd</code> and the legacy bridge are <code>compatibility_only</code>; neither logical profile is the other's fallback. | The Stock sidecar owns a bounded HTTP/1.1 exchange; the version-pinned patched module maps selected borrowed entity ranges to Common/libmodsecurity. | Stock sidecar owns P1--P4 in its component boundary; patched native P1--P4 need separately selected HTTP/1 identity-range evidence. | The current host-family target is <code>full-lifecycle-lighttpd-patched</code>; it is not Stock-sidecar or native-Stock host evidence. | Compression, HTTP/2, unselected buffering, and strict client abort are <code>out_of_scope</code>. | `build-lighttpd`, `check-config-lighttpd`, `start-smoke-lighttpd`, `runtime-smoke-lighttpd`, `full-lifecycle-lighttpd-patched`, `evidence-check-lighttpd` |

The root Makefile retains aliases such as `full-lifecycle-haproxy`,
`full-lifecycle-envoy`, `full-lifecycle-traefik`, and
`full-lifecycle-lighttpd` for their selected targets. Use the explicit target
identity in evidence and documentation so a compatibility execution cannot be
misclassified as full lifecycle.

## Configuration contract and security-relevant defaults

Configuration has separate host/connector, Common Runtime, and ModSecurity
Engine layers. A value at one layer does not implicitly configure another.

| Configuration location or input | Owner | Purpose | Status and boundary |
| --- | --- | --- | --- |
| `modsecurity-connectors/<name>`, its template `connectors/<name>/`, and versioned profile files | Parent connector | Host syntax, host-specific service/middleware/filter configuration, installation/build inputs, and selected profiles. | `verified` as versioned configuration; a load does not prove traffic. |
| `modsecurity-core` configuration parser, with `common/runtime/msconnector_runtime.c` as the template of the runtime keys not yet ported | Parent core | Neutral `key=value` runtime configuration, limits, event path, and engine rule source. | `verified` parser/source contract; a key is not a host directive. |
| Framework `connector_suite/common/rules/` and product rule/configuration inputs | Framework test fixtures / Parent productive configuration | Targeted fixture rules are Framework-owned; productive rules are explicit product inputs. | `documented_not_runtime_verified` until used by matching scoped evidence. |
| `modules/ModSecurity-test-Framework/tests/` and Framework variables | Framework | Reusable cases, rules, schemas, catalog selection, runner defaults, and normalization. | Framework-owned test inputs; parent records the host-specific effective configuration. |
| `BUILD_ROOT`, `EVIDENCE_ROOT`, `VERIFIED_RUN_ROOT`, ports, binary paths, and UDS paths | Invocation/CI operator | External build/cache/runtime/log/evidence location and host launch values. | Local/runtime values; never versioned secrets or capability proof. |
| Secrets, credentials, cookies, tokens, and private keys | External secret mechanism | Runtime authentication or private deployment input when required. | `out_of_scope` for versioned examples, reports, and this concept. |

| Control | Source-backed default or selected value | Security effect and classification |
| --- | --- | --- |
| `enabled` | Common Runtime default `off`. | It is fail-open with respect to Common enforcement until explicitly enabled; it is not a repository-wide host failure policy. |
| Header limits and `max_event_json_bytes` | Common Runtime defaults bound header/event metadata. | Body working buffers are incremental and do not select a total inspection limit. |
| `SecResponseBodyLimit` / `SecResponseBodyLimitAction` | Engine rule configuration only; no connector option or default. | libModSecurity alone decides response inspection limit, Reject, and ProcessPartial. |
| `SecRequestBodyLimit` / `SecRequestBodyLimitAction` / `SecRequestBodyNoFilesLimit` | Engine rule configuration only; no connector option or default. | Native libModSecurity selects request inspection and preserves actual DetectionOnly semantics; bounded authorization host profiles remain separately documented limitations. |
| `default_block_status` and `default_error_status` | Common Runtime defaults `403` and `500`. | For a disruptive native intervention without a redirect URL, an allowed engine block status is preserved; every other status maps to an allowed `default_block_status`, otherwise `403`. A nonempty redirect URL preserves a 3xx status or maps another status to `302`. This canonicalization does not replace the separate Common `invalid_engine_response` policy and does not prove a uniform fail-closed response. |
| `response_body_mode` and `phase4_mode` | Common Runtime defaults `none` and `off`. | No P4 input is processed by default. `off` preserves native intervention/error handling; explicitly selected `safe` or `strict` governs the supported late action, not body-size limits. Native engine Reject results and genuine errors remain failures. |
| Envoy `failure_mode_allow` | Selected `ext_proc` templates set `failure_mode_allow: false`. | Selected configuration documents fail-closed processor-reachability handling; it is not evidence for every Envoy deployment. |
| `rules_remote_key` / `rules_remote_url` and external downloads | Policy A: registered configuration inputs are technically disabled. | Any nonempty remote-rule configuration is rejected before a loader, download, origin fallback, or secret forwarding path; a future policy would require separate review and evidence. |

The shared source defaults are defined in `modsecurity-core`
(`options` module), ported from the former `common/include/msconnector/options.h`. An explicitly selected Safe or Strict
example is not a change to the source default.

The documented selected core reports Safe P4 as requested `deny`, actual
`log_only`, visible HTTP 200, and no connection abort after a committed
response. This is a bounded late-intervention observation, not a global
availability or security default, and it must not be used to characterize an
unrun Apache native-host P4 result.

## Test, evidence, and report model

| Layer | What it can establish | What it cannot establish |
| --- | --- | --- |
| Syntax check | The checked file parses under the named tool. | Product behavior, host traffic, or security. |
| Contract test | The explicit source, schema, path, privacy, or wiring contract. | A real host execution. |
| Unit test | A focused function or component behavior with test-controlled inputs. | A host lifecycle or production result. |
| Build | The selected source/build stage completes. | Configuration loading or traffic behavior. |
| Configuration check | Selected configuration parses or loads. | Request/response behavior or rule coverage. |
| Smoke test | The narrow host/service exercise named by its target. | Full lifecycle, catalog completeness, or promotion. |
| Runtime test | Its explicitly recorded host observation. | Other profiles, protocols, or unrecorded capabilities. |
| Full-lifecycle test | The selected profile and required artifact production. | Production readiness, complete matrix, CRS, or all protocols. |
| Canonical evidence | A run-scoped result bound to connector, selected profile, rules, configuration, run ID, and required artifacts. | A new run or a wider product claim. |
| Generated report | A generator's representation of its declared inputs. | Current truth when its inputs are stale or absent. |
| Production release decision | A separately reviewed operational decision. | Automatic consequence of any preceding layer. |

All former Parent test classes now belong to Framework, including repository
governance, product contracts, connector-specific seams and provisioning tests.
The earlier placement assessment and recommendations to retain tests in Parent
are superseded. Until the Framework tests the Rust crates, the crates' own
Rust tests (`make test-rust`) are the Parent's test evidence.
Historical tests and reports retain their original evidence scope; relocating
them creates no new runtime evidence.

Current generated reports must be interpreted with freshness. The generated
`report-freshness.generated.md` identifies the older run
`2026-06-16T19-12-00Z-614c8049` and marks many reports `stale`, `skipped`, or
`skipped_stale_input`. Therefore those snapshots are `unknown` for current
promotion. They neither override nor independently verify the bounded current
core report; refresh them only through their generators after valid inputs are
available.

## Security model

| Boundary | Required rule |
| --- | --- |
| Untrusted HTTP data | Treat request/response method, URI, headers, body ranges, status, and protocol metadata as untrusted; validate bounded neutral mappings before Common/runtime use. |
| Limits and buffering | Enforce documented header/body/event limits and preserve no connector-owned complete response buffer across callbacks. A terminal EOS fragment may be held only for its one bounded finalization call. |
| Paths and symlinks | Use safe external roots; validate artifact/config paths and do not let generated/runtime output escape the selected root. |
| Downloads and provenance | Use explicit workflows, declared source/pins/checksums where provided, and no silent system-binary or network fallback. |
| Intervention ownership | Separate requested engine decision from confirmed host action; copy redirect data into the host owner; do not fabricate a client-visible result after commit. |
| UDS and services | Keep Traefik-style local sockets private, permission-restricted, bounded, and cleaned up on all connection outcomes. |
| TLS redirects and headers | Apply host validation before setting redirect/location output; do not log redirect tokens or untrusted header values without sanitization. |
| Logging and redaction | Keep events/results payload-free and bounded; omit bodies, cookies, authorization, credentials, private keys, and secret configuration. |
| CI and workflows | Pin actions and validate repository paths/contracts; CI success is not a host runtime security claim. |
| Failure policy | Document a host-specific fail-open/fail-closed decision; do not infer one from Common defaults or Safe P4 behavior. |

No confirmed security finding is promoted by this concept. Unconfirmed scanner
candidates or historical notes remain unconfirmed until a source-to-sink
analysis and the applicable evidence record validate them.

## Extension rules for a feature or new connector

Use this order for a new connector or a material cross-connector feature:

1. Describe the host integration model and set the architecture boundary.
2. Declare the selected lifecycle phases, commit boundary, and explicit exclusions.
3. Reuse `modsecurity-core` contracts for neutral lifecycle, limits, decisions, logging, and errors.
4. Implement host-specific mappers, hooks/filters/services/middleware, actions, and the `Ops` implementation over `modsecurity-rs` in the host's crate under `modsecurity-connectors/`.
5. Document ownership, borrowed data, intervention/redirect lifetime, and cleanup on success and error paths.
6. Provide reproducible build, packaging/installation, and versioned configuration.
7. Add product-contract tests and host-specific test adapters in Framework; keep productive host behavior in Parent.
8. Create or adapt the Framework adapter; reuse Framework cases, schemas, runners, and normalizers.
9. Analyze trust boundaries, limits, redaction, downloads, UDS/transport permissions, and failure policy.
10. Add complete English and German product, connector, configuration, lifecycle, and limitation documentation.
11. Run the required source/contract/configuration checks and produce scoped runtime evidence when making a runtime claim.
12. Generate reports through their generator and distinguish fresh canonical artifacts from stale snapshots.
13. Update the Change Record and any affected ADR, then reconcile both with the final diff and actual checks.

## Current deviations from the target concept

| Area | Desired state | Current observed state | Deviation | Recommended follow-up | Priority | Repository |
| --- | --- | --- | --- | --- | --- | --- |
| Rust migration | Every host connector is a Rust crate over `modsecurity-core` and `modsecurity-rs`. | `modsecurity-core` ports the Common layer except the runtime core, the MRC1 transport, the HTTP authorization service and parts of the MRC1 client and JSONL event writer. The Envoy ext_proc crate is a protocol skeleton; the other hosts have scaffolds. The C/Go connectors in `connectors/` no longer build. | No functional host connector. | Finish the runtime port, then rewrite the connectors one host at a time; remove each template when its crate is complete. | High | Parent |
| Binding target concept | One explicit product-monorepo target source. | Current architecture is current-state focused; no target concept existed. | Addressed by this document, pending review/acceptance. | Keep this concept current and link future ADRs. | High | Parent |
| ADR process | Small versioned ADR process for durable cross-connector choices. | No ADR directory/process was found. | Addressed by `docs/decisions/README.md`; no retrospective ADRs are created. | Accept `ADR-001` through `ADR-005` only when each decision is ready. | Medium | Parent |
| Capability integration modes | Selected profile and capability metadata agree. | HAProxy, Envoy, Traefik, and lighttpd manifests name legacy/alternate modes while current route docs name selected native routes. | `documented_not_runtime_verified` metadata divergence. | Align metadata/manifests and generators in a separate reviewed change. | High | Parent |
| Runtime report provenance | A current profile-matching canonical artifact set backs any runtime label. | Current reports record no selected-core run; the stale 2026-07-12 results were removed. | Runtime status is `unknown`. | Run the selected core and record its evidence revision before promoting any runtime status. | High | Parent + Framework |
| Generated report freshness | Current reports derive from fresh inputs for the checked revisions. | Many generated reports cite the older `2026-06-16T19-12-00Z-614c8049` input and are `stale` or skipped. | They are `unknown` for current promotion. | Reproduce/refresh through the generator with valid inputs; do not hand edit. | High | Parent + Framework |
| Common design note | Current design notes describe selected product routes. | `common/docs/design.md` and `common/docs/design.de.md` now state the current Common boundary and distinguish compatibility material from selected routes. | Addressed by `CR-20260714-common-design-note` and the Common design-note contract in `check-bilingual-docs`. | Keep the note synchronized with the binding concept, architecture, and connector guides when selected routes change. | Medium | Parent |
| Test boundary | All tests and test infrastructure belong to Framework; Parent retains product and pinned entrypoints. | Implemented in the migration worktree; final integration and host validation remain required. | Rust crates are not yet tested by the Framework. | Complete revision-bound validation and independent PR delivery. | High | Parent + Framework |
| Generator/output ownership | Framework owns test-report generators; outputs are declared external run artifacts or generator-managed versioned snapshots. | Existing historical Parent reports remain historical. | Runtime freshness is unverified until inputs are revalidated. | Regenerate through the declared Framework generator; never hand edit generated evidence. | Medium | Parent + Framework |
| Connector self-sufficiency | Every connector and `common/` can form a documented buildable/installable product. | Root targets and connector material exist, but packaging/install completeness is not established uniformly by a single current evidence record. | `documented_not_runtime_verified`. | Audit each connector's build/packaging/install contract and record bounded results. | Medium | Parent |
| Uniform observable contracts | Shared phase, limit, intervention, logging, cleanup, configuration, and evidence meaning across hosts. | Host implementations necessarily differ; selected core is bounded and strict/protocol coverage is incomplete. | Differences are allowed only when explicit; broader equivalence is `out_of_scope`. | Add targeted evidence/ADR work for strict behavior and protocol scopes. | Medium | Parent + Framework |

## Definitions and known limits

| Term | Binding definition |
| --- | --- |
| supported | A feature is supported only for the named connector, selected profile, documented scope, and required evidence level; it is never implied by source presence alone. |
| selected profile | The explicit profile/target identity used by the root lifecycle contract for a connector, such as `ext_proc` or `native-htx-filter`. |
| compatibility path | A separately retained alternate, legacy, example, or migration route that cannot substitute for a selected profile. |
| experimental | An explicitly labeled non-stable scope requiring its own evidence and limitations; this document does not silently label any selected core route experimental. |
| runtime verified | A run-scoped claim backed by the required canonical host artifacts, selected profile, effective configuration, rule input, and result/event validation. |
| not executed | A deliberate non-run status; it is not PASS, FAIL, or unsupported. |
| blocked | A declared prerequisite is absent, unsafe, or intentionally unavailable; it is not a negative capability result. |
| unknown | The repository evidence does not establish the current fact, behavior, freshness, or promotion state. |
| production ready | A separate release/operations decision with its own evidence and risk acceptance; no selected core PASS automatically means this. |
| generated evidence | Output produced by a declared generator from identified inputs; it remains valid only within its freshness/provenance contract and is never hand edited. |
| manually maintained documentation | Versioned reader-facing prose or Change Record maintained by people/agents, bilingual when required, and not a replacement for raw or generated runtime artifacts. |

Known limits are restricted to repository evidence: the selected evidence is an
HTTP/1.1 compact core; extended catalogs are `NOT EXECUTED`; generated report
freshness is uneven; strict post-commit enforcement, CRS, complete HTTP/2/3,
compression/unselected buffers, complete matrix coverage, long-running
resilience, and production readiness are `out_of_scope` unless separate
evidence says otherwise. Capability/compatibility declarations must not be
used to bypass those limits.

## Decision process and related references

Use the bilingual [ADR guidance](decisions/README.md) for durable decisions;
the recommended first decisions are the parent/Framework boundary,
host-neutral core (`modsecurity-core`), shared P1--P4 semantics, connector self-sufficiency,
and parent-versus-Framework tests. Do not backfill a large historical ADR set
without a focused decision task.

Read this document before a material architecture, lifecycle, connector, test
boundary, or security change. Then read the current
[architecture](architecture.md),
[testing and evidence](testing-and-evidence.md), the
[shared transaction and phase contract](../common/docs/transaction-phase-contract.md),
the applicable connector template, and the related Change Record. The local Codex context is
only working support; this versioned concept is the product's target-state
source.
