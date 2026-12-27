# Change Record: CR-20261214-parent-capability-manifests-native-route

**Language:** English | [Deutsch](CR-20261214-parent-capability-manifests-native-route.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-parent-capability-manifests-native-route |
| Date (UTC) | 2026-12-14 |
| Base revision | `8dbd1357809661c1add93c89777a75a2721483c6` |

## Motivation and problem statement

A repository evaluation found that the three connector capability manifests named the retained compatibility route in their top-level `integration_mode` field while the project's selected integrations are the native routes. The ground truth is the Parent readiness report "Selected integration" column: HAProxy `native-htx-filter`, Envoy `ext_proc`, Traefik `native-traefik-middleware`. The same mismatch appears in manifest rows whose reason text calls the compatibility route "the selected" integration.

## Acceptance criteria

1. Each of the three manifests carries exactly one `integration_mode` value that matches the selected native route as named by the readiness report, the common design selected-route table, and the pinned runtime-observation schema token for that connector.
2. No manifest row or claim describes the compatibility route (HAProxy SPOE/SPOP, Envoy ext_authz, Traefik forwardAuth) as the selected route.
3. No capability state, evidence stage, or source-contract entry changes; no product code changes; the unrelated `phase4_pre_commit_deny` manifest gap is not touched.
4. The generated capability catalog is refreshed only through its generator, and the manifest validator passes.

## Implementation decision and rationale

`integration_mode` values: HAProxy `spoe-spop-agent` -> `native-htx-filter`; Envoy `http-ext-authz-service` -> `ext_proc`; Traefik `http-forwardauth-service` -> `native-traefik-middleware`. These identifiers are the canonical selected-route tokens used by `reports/current/readiness.md` (Selected integration column), the common design selected-route table guarded by the bilingual-docs check, the `check-six-connector-core-completion` identity table, and the `runtime-observation.schema.json` token constraints (`haproxy-native-htx-filter`/`native-htx-filter`, `envoy-ext-proc-service`/`ext_proc`, `traefik-native-middleware`/`native-traefik-middleware`). For HAProxy, the raw HTX event metadata reports the shorter `native-htx` string; the manifest uses the canonical schema token `native-htx-filter` that the harness records in results and decisions.

Corrected rows (reason text only; no state changed):

- HAProxy `host_model_constraints` and capability rows that called the compatibility configuration "the selected SPOE/SPOP configuration/host path": `response_body_buffered`, `response_body_streaming`, `phase4`, `response_body_incremental_ingest`, `phase4_end_of_stream_evaluation`, `response_body_decompression` ("the selected ..." -> "the checked-in ...").
- Envoy rows that called ext_authz "the selected ... integration/path/host model": `request_body_streaming`, `phase4_rule_evaluation`, `late_intervention_log_only`, `late_intervention_abort`, `late_intervention_status_metadata`, `request_body_incremental_ingest`, `content_type_scope` ("the selected ..." -> "the ext_authz compatibility ...").
- Traefik rows that called forwardAuth "the selected ... integration/host model/path": `phase4_rule_evaluation`, `late_intervention_log_only`, `late_intervention_abort`, `late_intervention_status_metadata`, `content_type_scope` ("the selected ..." -> "the forwardAuth compatibility ...").

## Changed files

`connectors/haproxy/capabilities.json`, `connectors/envoy/capabilities.json`, `connectors/traefik/capabilities.json`, and this EN/DE Change Record. The generated capability catalog pair under `docs/generated/` was regenerated through its generator and is content-identical to the tracked files (it is a static capability-contract stub and does not embed per-connector manifest rows).

## Commands executed

- `make capabilities-haproxy capabilities-envoy capabilities-traefik`: PASS; the no-CRS catalog `select` step read each edited manifest and emitted a capability plan per connector.
- `connector_capabilities.py check` (Framework evidence collector): PASS, `ok connectors=6 capabilities=60`.
- `connector_capabilities.py generate --output-dir <scratch outside the checkout>`: PASS; the rendered aggregate catalog lists `Integration: native-htx-filter` (HAProxy), `ext_proc` (Envoy), `native-traefik-middleware` (Traefik).
- The `generate-common-docs.py` generator for the `docs/generated` catalog pair: PASS; `git status` showed no change to the tracked pair.
- `make check-bilingual-docs`: PASS. `make check-doc-links`: PASS. `make check-common-sdk-contract`: PASS. `make check-connector-config-reference`: PASS. `make check-no-crs-doc-consistency`: PASS. `make check-remaining-connectors-common-adoption` and `make check-remaining-connectors-claim-policy`: PASS.
- `ci/tools/new-change-record.py create`: created this record pair.

## Security impact

No code, configuration, security check, or secret path changes. The manifests now name the selected native route and stop labeling the compatibility route as selected; the compatibility routes remain explicitly bounded and unpromoted.

## Runtime evidence

None produced and none required: this change is declarative manifest text only. No connector host run, no canonical No-CRS run, and no capability-state promotion is claimed. All capability states and evidence-stage statuses are unchanged.

## Known limitations

The capability rows still describe the implementation level of the compatibility/logical profiles (states are unchanged by design and scope); a later change may re-derive per-route states for the native routes. The HAProxy event-level identifier remains `native-htx` in raw event metadata while the canonical result identity is `native-htx-filter`; this record aligns the manifest to the canonical token.

## Remaining risks

Readers must continue to use the manifests' `logical_transaction_contract` objects for P1-P4 contract assessment of the composite compatibility profiles; this change does not alter those objects.

## Checks not run and rationale

- `make check-generated-report-layout`: FAIL, pre-existing and environmental. It reports missing untracked runtime manifests (`reports/testing/generated/manifest/report-refresh-manifest.generated.json`, `verified-run-manifest.generated.json`) that only a verified report run produces; the identical failure was reproduced with the pristine manifests restored.
- `make check-protocol-evidence`: blocked locally; it requires `PROTOCOL_ARTIFACT_DIR` from a canonical protocol run.
- The `check-no-crs-*` runtime-evidence checks (result schema, evidence completeness, capability consistency, claim policy, artifact layout, body-payload absence, status consistency, protocol client): not run; each requires a validated canonical No-CRS run directory, which this declarative change does not produce.
- Full `make lint` aggregate and SonarCloud: not run locally; CI will run them on the pull request.
- Security tools were only partially installed in this environment (govulncheck and staticcheck blocked by a Go toolchain version mismatch); no check in this change depends on them.

## Final diff and review status

Uncommitted working-tree change for review; three manifests plus this record pair. Draft for review; no commit or push was made from this run.
