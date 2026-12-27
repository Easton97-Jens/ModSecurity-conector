# Change Record: CR-20261214-blocking-hold-defaults

**Language:** English | [Deutsch](CR-20261214-blocking-hold-defaults.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-blocking-hold-defaults |
| Date (UTC) | 2026-12-14 |
| Base revision | `d02bc178` (master nach #557/#558) |

## Motivation and problem statement

The request-body hold policy (#558) requires blocking-capable selected profiles to hold the request body until the Common Phase 2 verdict; incremental sending is permitted only at P4. Until now, HAProxy HTX, Envoy ext_proc, and Traefik native held only through opt-in modes. This change makes the hold the default of every blocking example bundle and its configuration machinery; NGINX and lighttpd already hold and need no change; the Apache pre-forward gate remains design-only and stays the documented gap.

## Acceptance criteria

- The `safe`, `strict`, and `all` bundles of Envoy ext_proc render Envoy's buffered request-body mode and tell the Common runtime `request_body_mode=buffered`; the `off` bundle and the built-in streamed opt-out stay `STREAMED`/`streaming`.
- The built-in Envoy template defaults to `EXT_PROC_REQUEST_BODY_MODE=BUFFERED`; `STREAMED` remains available for non-blocking deployments.
- The Envoy Common runtime-config script honors `ENVOY_EXT_PROC_REQUEST_BODY_MODE=streaming|buffered` (default streaming, existing runs unchanged).
- The HAProxy HTX `safe`/`strict`/`all` bundles pair `option http-buffer-request` with `request-body-mode buffered`.
- The Traefik native-UDS `safe`/`strict`/`all` bundles select the pre-upstream hold via an absolute private `requestHoldDirectory`; `off` stays without the hold.
- Guides, READMEs, and the policy table state the new defaults and the remaining Apache gap.

## Implementation decision and rationale

Bundle-level defaults plus script mode selection instead of a code change: the hold modes are already merged and host-tested (#549, #551, #554); flipping the blocking-profile defaults exercises them as the policy requires. One combined connector change per the operator's direction so the routing examples, scripts, and documentation move together. The Framework side (buffered runtime harness variant with a Phase 2 deny receipt probe whose upstream marker must stay absent, and the transition consistency contract) is prepared in Framework PR #289; parent CI that asserts bundle body modes passes after that PR merges and the pin advances.

## Changed files and tests

- `examples/envoy/ext-proc/{safe,strict,all}/envoy.yaml.in` and their `msconnector-runtime.conf`
- `examples/haproxy/{safe,strict,all}/haproxy-htx.cfg`
- `examples/traefik/native-uds/{safe,strict,all}/traefik-dynamic.yaml`
- `connectors/envoy/config/prepare_envoy_ext_proc_config.sh` and `prepare_envoy_ext_proc_runtime_config.sh`
- `connectors/envoy/README.md`/`.de.md`, `connectors/traefik/native_middleware/README.md`/`.de.md`
- `docs/connectors/{envoy,haproxy,traefik}.md`/`.de.md`, `docs/connectors/request-body-hold-policy.md`/`.de.md`
- this EN/DE Change Record pair

Executed checks: `bash -n` on both scripts; `check-bilingual-docs` (parent CI copy), `check-repository-path-references`, `check-doc-links`: pass; generated configuration references verified current via `generate-connector-config-reference.py --check`; Framework `test_logical_connector_all_examples` materialization and request-body-hold consistency tests: pass against this tree.

## Commands executed

`bash -n` on both scripts; `check-bilingual-docs` (parent CI copy), `check-repository-path-references`, `check-doc-links`: pass; generated configuration references verified current via `generate-connector-config-reference.py --check`; Framework `test_logical_connector_all_examples` materialization and request-body-hold consistency tests: pass against this tree.

## Security impact

Blocking profiles now hold the complete request body until the P2 verdict; a P2 deny leaves the upstream with zero body bytes on the selected routes. Non-blocking deployments keep streaming. No check is disabled; the fail-closed behavior of the hold modes is unchanged.

## Runtime evidence

No new host run belongs to this change; the buffered Envoy host run with the receipt probe requires the Framework harness variant (PR #289) and the pinned Envoy binary, exercised by CI after the pin chain.

## Known limitations

Apache does not satisfy the hold policy until its pre-forward gate is implemented and host-verified (design: `docs/connectors/apache-phase-gate-plan.md`). The Traefik hold remains experimental and requires the operator to provision the private 0700 spool directory. Envoy buffer sizing versus engine limits must be validated per deployment. The receipt probe in the Framework harness sends a fixed-length body; the chunked-body case is a follow-up.

## Remaining risks

Per-connector rollout must keep DetectionOnly and off profiles streamable and must not turn hold capacity into a silent forwarding fallback. The generated configuration references and the capability manifests still describe the previous streaming defaults until their follow-up updates.

## Checks not run and rationale

No live host run, no framework matrix, no local Sonar run belongs to this change; SonarCloud runs on the pull request. The parent CI checks that read the flipped bundles remain red until Framework PR #289 merges and the submodule pin advances; this is a documented dependency, not a suppressed check.

## Final diff and review status

Draft for review. Combined connector adaptation change; no Framework source change in this pull request, no workflow change, no evidence file change.
