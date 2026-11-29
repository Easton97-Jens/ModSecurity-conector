# Change Record: CR-20261129-envoy-classic-phase4-admission

**Language:** English | [Deutsch](CR-20261129-envoy-classic-phase4-admission.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-envoy-classic-phase4-admission |
| Date (UTC) | 2026-11-29 |
| Base revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation and problem statement

The classic Envoy C authorization service delegates responses to the private MRC1 observer. Its late intervention is log-only. The former configuration check accepted `phase4_mode=strict` before the adapter profile was applied.

## Acceptance criteria

Configuration checks and startup enforce the same profile admission. Classic MRC1 accepts `off` and `safe` and rejects `strict` before creating the listener. A Safe host run must still show request control, P3 denial, P4 log-only and cleanup.

## Implementation decision and rationale

Use one Common authorization entry point to create the runtime and set the adapter profile for both operations. Keep a process-lifetime copy of the Envoy registry entry for the classic adapter and set its effective Strict capability to zero. The executable routes for direct ext_proc and MSC2 use their own configurations.

For B4, the classic Envoy profile uses the HTTP request target for URI inspection. The Framework's HTTP authorization template preserves Envoy's path and query. Each header remains available according to the forwarding configuration.

## Changed files

- `common/runtime/http_authorization_service.c`
- `connectors/envoy/src/envoy_ext_authz_service_main.c`
- `docs/connectors/envoy.md` and `docs/connectors/envoy.de.md`
- This Change Record and its German companion

## Commands executed

- `rtk make build-envoy` with a private build root and the pinned ModSecurity 3.0.17 SDK completed successfully.
- The built binary returned 0 for `--check-config` in `off` and `safe`, and 1 for `strict`. The Strict `--serve` check returned 1 with the profile rejection while the test held the requested port.
- The native Framework `run_envoy_connector_runtime.sh` ran with explicit Framework root, private socket directory, the Safe response-phase fixture and the newly built service. Exit 0.

The follow-up uses the existing profile-admission diagnostic without an additional runtime accessor. The pinned Framework's standalone authorization timeout checks for incomplete headers and body both linked and passed.

## Security impact

An unsupported Strict setting fails closed before traffic. The independent admission check binds the reported failure to profile support before listener setup. Existing private UDS and fail-closed host controls were exercised by the Safe smoke.

The HTTP authorization entry point emits fixed runtime-creation diagnostics. The diagnostic identifies the adapter and the failure stage.

## Runtime evidence

The Safe host returned 200 for allow, 403 for P1 and P3, and 200 for P4 with correlated response-phase events. The UDS preflight passed and the harness stopped its processes. The smoke retains `response_body_verified=false` and `production_ready=false`. The exact local run is `e06-final.uMbjXZjm`.

After B4, the build and the unmodified native Safe smoke passed again. A separate loopback control used an exact path-and-query rule and observed HTTP 403 for the matching target and 200 for the allowed request. Both runs cleaned up their processes and private sockets. Evidence is under `e06-final.uMbjXZjm/b4`.

## Known limitations

This change qualifies classic MRC1 admission and its Safe smoke. The HTTP/1.1 Strict client effects and header-only P4 precommit on direct ext_proc and MSC2 have separate host results.

Classic HTTP authorization deployments must leave `http_service.path_prefix` and `http_service.path_override` unset to supply the downstream path and query.

## Remaining risks

The Common entry point is also used by HTTP authorization callers outside the selected Envoy route. Their profile capabilities remain defined by their respective adapters.

## Checks not run and rationale

Full repository CI and local Sonar were outside this validation. Local Sonar was suspended by the operator.

## Final diff and review status

Reviewed locally in the isolated Parent checkout against `0c2698a2f75993510be85403827524f3d1958b77`. Publication remains pending.
