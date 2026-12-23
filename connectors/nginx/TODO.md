# NGINX Planning

**Language:** English | [Deutsch](TODO.de.md)

Status: native NGINX module; canonical capability manifest present
Canonical No-CRS status: `supported_not_verified` / `NOT EXECUTED`

Framework catalog and integration guidance is in
`modules/ModSecurity-test-Framework/docs/catalog-and-cases.md` and
`modules/ModSecurity-test-Framework/docs/connector-integration.md`.

- [x] License requirements of the imported code: Apache-2.0, recorded per file
  in [ORIGIN.md](ORIGIN.md) and `SOURCE_MAP.json`, text in `licenses/nginx/`.
  Check each further import before adapting it.
- [x] Module build strategy: the dynamic module is the
  [supported build](../../docs/build/compilers/nginx.md). `config` keeps a
  static branch, which the test-only body-buffer fixture uses.
- [x] Capability flags for request body, response body, HTTP/2, and transaction
  ID are defined in `capabilities.json`.
- [ ] Audit log and reload have no capability flag. The flag catalog belongs to
  the Framework, so it has to define them first.
- Keep nginx-tests-derived cases in `modules/ModSecurity-test-Framework/tests/cases/connector-specific/nginx/`.
- [x] Filter ordering is documented under
  [Filter order](README.md#filter-order).

## Coverage / Runtime Decision Matrix

The checked-in `capabilities.json` is the source contract for the new baseline.
It records the native Phase 1-4 paths as `implemented_not_asserted`. That
includes `phase4_pre_commit_deny`, which covers only local responses up to
64 KiB with a complete first body chain. No value is promoted to `verified`
until a current canonical result exists under
`$EVIDENCE_ROOT/nginx/<run-id>/`.

- [x] Coverage decision matrix reviewed.
- [x] No local tests folder.
- [x] External framework test paths referenced.
- [x] `MSCONNECTOR_COMMON_INC=$CONNECTOR_ROOT/common/include` build contract documented.
- [x] Legacy `phase1_header_block` runtime smoke evidence documented.
- [x] Legacy `/src` `make test-no-crs` result documented; it is not the
      canonical No-CRS baseline introduced by this branch.
- [ ] Current `/src` `make test-with-crs` PASS documented; current result is
      FAIL because `action_status_401_phase1_block` expected 401 and observed
      403.
- [x] Current `/src` With-CRS `crs_sqli_anomaly_block` PASS documented.
- [ ] Phase 1 runtime evidence documented for more than the current smoke case.
- [ ] Phase 2 request-body runtime evidence documented.
- [ ] Phase 3 response-header runtime evidence documented.
- [ ] Phase 4 response-body runtime evidence documented.
- [x] Inspect the current pinned host for an applicable HTTP/2 lane: its
      `nginx -V` configuration has no `--with-http_v2_module`, so no HTTP/2
      lifecycle case is executed or claimed for that host build.
- [ ] RESPONSE_BODY blocking verified.
- [ ] Audit/log evidence documented.
- [ ] Negative/pass-through case documented.
- [x] Connector status remains `partial` until matrix is complete.
- [ ] `make no-crs-baseline-nginx` produces current canonical evidence.
- [ ] `make evidence-check-nginx` validates schema, claims, layout, events, and
      capability consistency for that same run.

## Canonical Phase-4 evidence

The source contract keeps the executable response-body and late-intervention
facets at `implemented_not_asserted` until one current canonical NGINX host
run proves each behavior separately. `phase4_pre_commit_deny` has the same
state: Safe and Strict can evaluate Phase 4 before the headers of a small local
response leave NGINX. Every other response has already released its headers.

- [ ] Record `phase4_rule_observed` with rule `1100301`; a rule observation
      must not be rewritten as a visible 403 requirement.
- [ ] Record `phase4_deny_before_commit` for that local-response path only. A
      proxied, larger, or streaming response cannot establish an uncommitted
      response.
- [ ] Verify safe post-commit behavior as requested `deny`, actual `log_only`,
      unchanged visible status, and `late_intervention=true`.
- [ ] Verify strict post-commit behavior as actual `abort_connection` with
      `connection_aborted=true`; a prior client status may remain visible.
- [ ] Verify metadata-only events with original host status, requested WAF
      status, visible client status, requested action, and actual action.
- [ ] Preserve `NOT EXECUTED` when a current canonical run is absent; do not
      infer `PASS` from filter wiring or from a Phase-4 rule ID.
