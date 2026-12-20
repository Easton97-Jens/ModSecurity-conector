# Envoy Connector TODO

**Language:** English | [Deutsch](TODO.de.md)

## Current assessment (2026-12-15)

Selected core route: `ext_proc`. The assessment base is Parent `506f8e06`
and Framework `0bf377f8`. The central
[readiness report](../../reports/current/readiness.md) is the sole location
of the latest validated core result. Older smoke and compatibility notes
below are historical partial evidence.

The pinned Framework includes NGINX PR #299 (merge `adafdf0c`) with
`h1-h2` CI wiring. The inventory contains 77 active selectors with 100 cases
and 1,156 additional offline selectors with 2,644 cases. These catalogue
counts establish no execution or PASS.

Test update (2026-12-15): the Framework candidate passed 16/16 native host
cases; a separate protocol rerun passed 29/29 result rows, and the focused
HTTP/2 Safe host run passed 7/7 cases again on clean Parent `506f8e06`
and pinned Framework `0bf377f8` sources, with native HTTP/2 and cleanup PASS.
The earlier H2 run on a dirty Parent worktree remains historical evidence.
These counts describe separate runs and overlapping case IDs.
The pinned Parent `506f8e06` CRS CI cell still fails because its native bridge
rejects the configured buffered request mode. The independent product fix
[PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573)
passed the real CRS/no-MRTS host run `envoy-crs-buffered-88fa917-r5` on
product commit `88fa917a` with pinned Framework `0bf377f8`: exit 0, runtime
`PASS`, selected `crs_sqli_anomaly_block` case HTTP 403 for rule 942270,
and `CONTRACT_VALIDATED` with zero errors or mismatches. This selected case
used a fixed-length body. The six-route core, chunked Phase-2 deny with zero
backend receipt, and decompression followed by response inspection remain
open. See the [detailed Envoy report](../../reports/testing/2026-12-15-envoy-ext-proc-test-results.md).

Status: targeted `minimal_runtime_smoke` for the real HTTP `ext_authz` request path
Current canonical No-CRS status: see [readiness](../../reports/current/readiness.md).
Metadata evidence states: `compile_verified`, `minimal_runtime_smoke`, and `connector-gap`.

Canonical capability source: `connectors/envoy/capabilities.json`.

Global gate definitions are consolidated in
`docs/connectors/README.md` and `docs/testing-and-evidence.md`.

## Phase 0: Scaffold

- [x] Connector directory created
- [x] README present
- [x] TODO present
- [x] docs present
- [x] harness contract documented
- [x] src placeholder documented
- [x] no local `connectors/envoy/tests` folder

## Phase 1: Origin / Metadata

- [x] `ORIGIN.md` added
- [x] `SOURCE_MAP.json` added
- [x] `metadata.*` added
- [x] upstream Envoy source documented as not selected/imported
- [x] imported upstream license documented as not selected because no upstream
      source was imported

## Phase 2: Bridge Starter Build

- [x] sidecar/HTTP bridge-starter approach documented
- [x] include paths documented for the bridge-starter build
- [x] bridge starter source builds
- [x] bridge CLI self-test runs
- [x] connector-owned C17 ext_authz service builds and links
- [x] Common runtime and real mapper callbacks are linked
- [x] Envoy SDK/API dependencies documented as not required for HTTP ext_authz
- [x] proxy-wasm/ext_proc dependencies documented as outside the selected path
- [ ] production adapter build logs documented

## Separate non-promoted ext_proc full-lifecycle host path

- [x] Pinned official Go Envoy proto/gRPC module and checksum lock added.
- [x] Connector-local `ExternalProcessor` stream service added with per-stream
      state, bounded incremental header/body callbacks, EOS cleanup, and
      cancellation cleanup.
- [x] Non-`BUFFERED` `STREAMED` request/response Envoy template and external
      materializer added.
      (2026-12-14 update: per the request-body hold policy the built-in
      template and the `safe`/`strict`/`all` bundles default to
      `EXT_PROC_REQUEST_BODY_MODE=BUFFERED` with `request_body_mode=buffered`
      in the runtime config; `STREAMED` remains the explicit non-blocking
      opt-out. See `docs/connectors/request-body-hold-policy.md`.)
- [x] Source/unit and tagged CGo tests cover chunks, EOS, cancellation,
      pre-response decisions, response commit ordering, and the conservative
      late-action result.
- [x] Replace `PassthroughEngine` in the normal executable with the reviewed
      Common/libmodsecurity transaction bridge. Source-only protobuf/unit
      builds retain passthrough only when no runtime config can be accepted.
- [x] Validate the pinned Envoy release against the materialized config and run
      a real local HTTP/1.1 P1/P2/P3/P4 Common/libmodsecurity host smoke with
      raw Common rule/action evidence and cleanup evidence.
- [x] Add an opt-in real HTTP/1.1 client-close-after-first-byte probe with an
      exactly-one unattributed terminal completion record
      (`grpc_context_canceled_unattributed` or `grpc_peer_eof`) and a healthy
      follow-up request. Its diagnostic sidecar is intentionally not canonical
      reset or client-cancel promotion evidence.
- [ ] Run HTTP/2, timeout, reset, and first-byte cases; a bridge now exists,
      but these cases remain unverified and must not be promoted.

## Phase 3: ModSecurity Bridge

- [x] libmodsecurity headers supplied through explicit/Framework environment
- [x] libmodsecurity library linked with local runtime rpath
- [x] ModSecurity transaction lifecycle delegated to `common/runtime`
- [x] targeted real rule evaluation executed through the Envoy ext_authz smoke

## Phase 4: Envoy Harness

- [x] connector-local `runtime-smoke-envoy` entrypoint implemented
- [x] harness command documented
- [x] missing dependencies are BLOCKED while real runtime errors fail
- [ ] canonical Framework evidence normalization consumes the connector-local
      summary/event artifacts and writes the shared `result.json` and manifest;
      keep this open until a current canonical run passes validation
- [x] real Envoy ext_authz runtime harness implemented
- [x] allowed request returns HTTP 200 in the local targeted smoke
- [x] blocked request returns rule-backed HTTP 403 through Envoy ext_authz

## Phase 5: No-CRS Runtime

- [ ] `make test-no-crs` executed for Envoy scope
- [ ] PASS/FAIL/BLOCKED counts documented
- [ ] Request-body delivery is exercised before Phase 2 is promoted beyond
      `configured_not_exercised`.
      (Update 2026-12-15: Framework #297 merged - the with-CRS/no-MRTS
      Envoy cell now defaults to BUFFERED and runs the receipt probe, so the
      recurring CI path exercises the hold; the open gate is the canonical
      standalone buffered host run beyond the CRS case.)
- [ ] `make no-crs-baseline-envoy` produces current canonical evidence.
- [ ] `make evidence-check-envoy` validates the result without treating the
      unsupported upstream response phases as failures or PASS.

## Phase 6: With-CRS Runtime

- [ ] `make test-with-crs` executed for Envoy scope
- [ ] CRS loaded/effective evidence documented
- [ ] PASS/FAIL/BLOCKED counts documented

## Phase 7: Coverage Matrix

- [ ] Phase 1/2/3/4 runtime status documented
- [ ] negative/pass-through status documented
- [ ] audit/log evidence documented
- [ ] RESPONSE_BODY blocking evaluated

## Phase 8: Promotion

- [ ] eligible for `adapter-owned`
- [ ] eligible for `runtime-smoke-verified`
- [ ] eligible for `crs-verified`
- [ ] eligible for more than `partial`

## Canonical Phase-4 architecture boundary

The selected HTTP `ext_authz` integration runs before upstream handling.  The
following source-contract facets are therefore
`unsupported_by_host_model`: `response_body_buffered`, `phase4`,
`phase4_rule_evaluation`, `phase4_pre_commit_deny`, `late_intervention`,
`late_intervention_log_only`, `late_intervention_abort`, and
`late_intervention_status_metadata`.

- [x] Classify selected Phase-4 cases as `UNSUPPORTED` with the ext_authz
      upstream-response boundary, rather than `NOT EXECUTED`.
- [ ] Do not treat request-side 200/403 evidence as response-body, late-action,
      original-status, visible-status, or connection-abort evidence.
- [ ] Reassess these states only for a different Envoy integration that actually
      receives the upstream response; that integration requires new host-path
      evidence and must not reuse ext_authz results.
