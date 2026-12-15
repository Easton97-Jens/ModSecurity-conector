# NGINX Planning

**Language:** English | [Deutsch](TODO.de.md)

## Current assessment (2026-12-15)

Selected core route: `native-nginx-http-module`. The assessment base is Parent `506f8e06`
and Framework `0bf377f8`. The central
[readiness report](../../reports/current/readiness.md) is the sole location
of the latest validated core result. Older smoke and compatibility notes
below are historical partial evidence.

The pinned Framework includes NGINX PR #299 (merge `adafdf0c`) with
`h1-h2` CI wiring. The inventory contains 77 active selectors with 100 cases
and 1,156 additional offline selectors with 2,644 cases. These catalogue
counts establish no execution or PASS.

Executed test status (2026-12-15): the pinned Parent `506f8e06` / Framework
`0bf377f8` H1 basic real-host run `nginx-basic-fresh-r11` passed 2/2 cases
(allow HTTP 200, deny HTTP 403), with exit 0. Its setup used the existing
`location_if_missing` Phase-4 log sink and the required docroot projection.
The native HTTP/2 host repeat passed 7/7 cases on clean Parent `506f8e06`
and pinned Framework `0bf377f8` sources, using the matching `h1-h2`
binary/module build and hash-bound case receipts. The earlier H2 run on
Parent `d3297c2e` remains historical; the repeat adds no new case IDs.
The header-helper behavior
tests passed 6/6 methods with GCC and the same 6/6 with Clang. A focused run
on the Parent Framework pin passed 3/3 native first-byte cases; its main
stage was blocked by a missing component manifest for the external binary.
A later managed pinned full-catalog host run produced 44 native operation
receipts; one rejected 17-byte Phase-2 limit case failed only because the
pinned Framework expected zero retained bytes instead of the observed bounded
16-byte prefix. The target received HTTP 403 and did not reach the backend.
An isolated real-host rerun and its independent validator passed after that
expectation was corrected in Framework PR #305; the pinned full-catalog
finalizer still failed. These separate, overlapping results do not complete
the full core, CRS, real chunked Phase-2 backend non-delivery, or compressed
response inspection. See the [detailed NGINX test report](../../reports/testing/2026-12-15-nginx-test-results.md).

Status: native NGINX module; canonical capability manifest present
Current canonical No-CRS status: see [readiness](../../reports/current/readiness.md).

Framework catalog and integration guidance is in
`modules/ModSecurity-test-Framework/docs/catalog-and-cases.md` and
`modules/ModSecurity-test-Framework/docs/connector-integration.md`.

- Verify license requirements before importing or adapting any code.
- Decide dynamic vs static module build strategy.
- Define capability flags for request body, response body, HTTP/2, audit log,
  reload, and custom transaction ID.
- Keep nginx-tests-derived cases in `modules/ModSecurity-test-Framework/tests/cases/connector-specific/nginx/`.
- Document filter ordering before implementation.

## Coverage / Runtime Decision Matrix

The checked-in `capabilities.json` is the source contract for the new baseline.
It records the native Phase 1-4 paths as `implemented_not_asserted`, except
for `phase4_pre_commit_deny`, which is `not_implemented` because the body
filter runs after the response-header path. No value is promoted to `verified`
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
      (Update 2026-12-15: Framework #299 merged (`adafdf0c`) - the canonical NGINX
      lane builds the h1-h2 profile, so the HTTP/2 applicability record is
      available; the open gates stay the backend-receipt evidence for a
      Phase 2 deny and the HTTP/2 transport runtime cases.)
- [ ] Phase 3 response-header runtime evidence documented.
- [ ] Phase 4 response-body runtime evidence documented.
- [x] The pinned CI lane selects the `nginx-h1-h2` profile and the active
      No-CRS NGINX execution sets `NGINX_PROTOCOL_PROFILE=h1-h2`.
      The canonical six-connector core remains HTTP/1.1; a current HTTP/2
      host-runtime result is assessed separately.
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
run proves each behavior separately. `phase4_pre_commit_deny` is explicitly
`not_implemented`: the native body filter has no pre-header response-body
decision point.

- [ ] Record `phase4_rule_observed` with rule `1100301`; a rule observation
      must not be rewritten as a visible 403 requirement.
- [x] Keep `phase4_deny_before_commit` out of the NGINX runner selection: the
      Phase-4 body-filter timing cannot establish an uncommitted response.
- [ ] Verify safe post-commit behavior as requested `deny`, actual `log_only`,
      unchanged visible status, and `late_intervention=true`.
- [ ] Verify strict post-commit behavior as actual `abort_connection` with
      `connection_aborted=true`; a prior client status may remain visible.
- [ ] Verify metadata-only events with original host status, requested WAF
      status, visible client status, requested action, and actual action.
- [ ] Preserve `NOT EXECUTED` when a current canonical run is absent; do not
      infer `PASS` from filter wiring or from a Phase-4 rule ID.
