# Change Record: Envoy buffered CRS runtime

**Language:** English | [Deutsch](CR-20261215-envoy-buffered-crs-runtime.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261215-envoy-buffered-crs-runtime |
| Date (UTC) | 2026-12-15 |
| Base revision | `ca39c6e1aedd4f4e44b65da7d40e83e397e47b35` |
| Product fix | `88fa917a24c4a27bdb930a91575586174e68a4f3` |
| Related assessment | [Envoy results in Parent PR #564](https://github.com/Easton97-Jens/ModSecurity-conector/blob/agent/parent-todo-refresh-20261214/reports/testing/2026-12-15-envoy-ext-proc-test-results.md) |

## Motivation and problem statement

The selected CRS/no-MRTS Envoy profile configures `request_body_mode=buffered` to hold a Phase-2 deny before forwarding. The native Common runtime bridge rejected every request mode other than `STREAMING`, so the service exited before a host request. The direct pinned run `envoy-crs-direct-r1` reproduced the error in `ext-proc-config-check.stderr.log`.

## Acceptance criteria

The selected buffered CRS route must start, deny the selected SQLi request before backend forwarding, preserve the streaming route, reject request `NONE` and nonstreaming responses, and complete cleanup without MRTS. The run must bind exact product and Framework revisions.

## Implementation decision and rationale

The bridge now admits only `STREAMING` or `BUFFERED` requests and still requires `STREAMING` responses. `NONE` requests and nonstreaming responses remain rejected, with the runtime destroyed on rejection. No request-controlled mode switch, rule or backend forwarding decision changed. The Go comment now states the actual admission contract.

## Changed files

- `connectors/envoy/ext_proc/internal/processor/common_runtime_bridge.c`: narrow request-mode admission and accurate error.
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`: accurate constructor contract comment.
- This EN/DE Change Record pair. Framework and MRTS gitlinks remain unchanged.

## Commands executed

- The pinned Framework `run-with-crs-no-mrts.sh envoy <run-id>` executed the real CRS v4.30.0 host route on the source candidate and the exact product commit; the final exact-commit invocation exited 0.
- The Framework runtime normalizer and `five_connectors_with_crs_no_mrts.py validate` passed on the intermediate source candidate after its caller supplied the missing Python path; both also ran inside the final exact-commit invocation.
- Secrets scans of changed sources and this record pair passed. The narrow mode-guard review found no obvious bypass.

## Runtime evidence

The real CRS v4.30.0/no-MRTS Envoy host run `envoy-crs-buffered-fixed-r3` on the uncommitted candidate returned the expected SQLi deny (HTTP 403, rule 942270). Its runtime normalization reported `PASS`, cleanup and no-MRTS checks passed, and the separate compatibility validator reported `CONTRACT_VALIDATED` with zero failures and mismatches. The outer script exited 1 only after the host run because its caller omitted the Framework `PYTHONPATH`; the normalizer and validator were then run directly with the required path and both exited 0. This intermediate run is not an exact-commit check.

The first exact-commit attempt `envoy-crs-buffered-88fa917-r4` built the product but stopped before host startup because the caller had not created its private test output directory. With that directory created, the complete exact-commit run `envoy-crs-buffered-88fa917-r5` exited **0**. Its runtime result is **PASS**; the selected `crs_sqli_anomaly_block` case returned HTTP **403** for rule **942270**. The compatibility result is `CONTRACT_VALIDATED` with zero failures and mismatches; cleanup and no-MRTS checks passed. The manifest binds product commit `88fa917a24c4a27bdb930a91575586174e68a4f3` and pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Local task artifacts are retained under the external CRS run root; they are not added to the PR.

## Security impact

The fix allows the explicit buffered request configuration used by the selected CRS Hold route. The response remains streaming, and existing Common append/EOS, rule evaluation, denial and cleanup checks remain in force. A narrow review found no obvious mode bypass.

## Known limitations

The selected CRS case used the reviewed fixed-length body fixture. It does not prove actual chunked-wire zero-backend Hold or compressed-response inspection.

## Remaining risks

Parent PR #564 still pins its previous product source, so its Envoy CRS CI result remains failed until this independent fix is integrated. The six-route readiness core and current-head CI remain separate gates.

## Checks not run and rationale

The full six-connector core was not rerun on this isolated two-file fix branch. A deep security scan was excluded at the user's request; the narrow review and existing checks remained in force.

## Final diff and review status

The product fix is committed as `88fa917a`; its exact-commit real CRS run passed. The branch changes only the two Envoy product files and this EN/DE Change Record. No Framework or MRTS gitlink was changed. Current-head CI will be reviewed after the PR is opened.
