# Change Record: CR-20261223-ext-proc-examples-and-ci

**Language:** English | [Deutsch](CR-20261223-ext-proc-examples-and-ci.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261223-ext-proc-examples-and-ci |
| Date (UTC) | 2026-12-23 |
| Base revision | `8be16b3b8dc7cad054f7676a3431181043bb346b` |

## Motivation and problem statement

A review of the connectors reported problems in the Envoy `ext_proc` adapter, in shipped example configurations, in the operations documentation, and in the triggers of the security workflows. Each point was checked against the code before this change.

## Acceptance criteria

- A phase error of one Envoy transaction stays local to that transaction when its finish succeeds.
- The changed HAProxy examples load with the pinned HAProxy build.
- The documentation describes what the code does.
- The security workflows also run for pull requests against `ModSecurity-conectoren`.
- No existing test loses its result.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| Envoy `ext_proc` | `Close()` reads the retained adapter error before the checked close. A retained phase error with a successful finish is now a local failure, like a phase error of the finish itself. An event that could not be written still counts as a service failure. |
| Envoy `ext_proc` | When the adapter itself rejects headers because of its limits, it no longer expects the engine to confirm that decision. |
| Envoy examples | The four `ext-proc` examples send the request attributes that the adapter needs. |
| HAProxy HTX examples | `rules-file` and `request-body-mode` are now in the order that the filter parser expects. |
| HAProxy SPOE example | The request-only example answers with 503 when no agent result is present. |
| Documentation | The authorization service listens on loopback only and runs transactions in parallel. New text describes private sockets that stay after a crash, and states that `ext_authz` and `forwardAuth` inspect only the forwarded headers. |
| Workflows | CodeQL, OSV, Scorecard, secret scan and the findings regressions also run for pull requests against `ModSecurity-conectoren`. |

The C function `msc_envoy_ext_proc_transaction_close_checked()` keeps its signature, because Framework tests call it. A small new function returns the retained error instead.

## Changed files

- `connectors/envoy/ext_proc/internal/processor/`: `common_runtime_bridge.c`, `common_runtime_bridge.h`, `common_runtime_engine.go`, `processor.go`
- `examples/envoy/ext-proc/{all,off,safe,strict}/envoy.yaml.in`
- `examples/haproxy/{all,safe,strict}/haproxy-htx.cfg`, `examples/haproxy/compatibility-spoe/haproxy-request-only.cfg`
- `docs/operations-and-security.md`, `docs/connectors/envoy.md`, `docs/connectors/traefik.md` and their German versions
- `.github/workflows/`: `ci-findings-regressions.yml`, `ci-security-codeql.yml`, `ci-security-osv.yml`, `ci-security-scorecard.yml`, `ci-security-secrets.yml`
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Go tests of the `ext_proc` processor with libModSecurity 3.0.19, including new local regression tests | exit 0 |
| Framework tests `test_envoy_bridge_failures` and `test_i10_envoy_finish` | 21 pass |
| Active test groups for Envoy, Traefik and lighttpd, and 4 Go modules | exit 0 |
| `haproxy -c` (3.2.29 with the HTX overlay) for the changed examples | HTX examples: rejected before, accepted now. SPOE example: accepted before and now |
| `actionlint` for the changed workflows and `test_ci_security_workflows` | no finding, 48 pass |
| Repository check scripts for Common, connectors and documentation | same result for every script as on the base revision |
| Example tests `test_logical_connector_all_examples` and `test_logical_connector_example_matrix` | one failing case each, the same as on the base revision |

## Security impact

The changes make the adapter more robust and the examples stricter. No check, limit or redaction becomes weaker. More security workflows run for the connector branch.

## Runtime evidence

No runtime evidence was collected or claimed. No Envoy or HAProxy host handled a request with this change.

## Known limitations

- `ext_authz` and `forwardAuth` still inspect only the headers that the proxy forwards. The examples stay unchanged, because forwarding cookies and credentials is a decision of the operator.
- A service with a private socket still refuses to start when an old socket file exists. This is intended; the documentation now describes the recovery.
- `test-connectors-with-crs-no-mrts.yml` still runs only for `master`, because a Framework test requires this trigger.

## Remaining risks

The regression tests for the `ext_proc` changes belong to the Framework and follow in a separate pull request. Until then, the active test groups do not cover these two cases.

## Checks not run and rationale

- Envoy and HAProxy host campaigns: they need a separate authorization.
- Local Sonar secrets scan: the scanner host was not reachable. `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
