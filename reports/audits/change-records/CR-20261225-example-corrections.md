# Change Record: CR-20261225-example-corrections

**Language:** English | [Deutsch](CR-20261225-example-corrections.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-example-corrections |
| Date (UTC) | 2026-12-25 |
| Base revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation and problem statement

Several shipped examples did not work as they were. NGINX rejected its example because the `events` section was missing. Traefik did not load the observer plugin of the forwardAuth example and answered every request with `404`. In the ext_authz and forwardAuth examples, rules on most request headers never matched, because the proxy did not forward those headers. With about 120 parallel requests, the ext_authz and SPOE/SPOP examples answered some of them with `503`.

## Acceptance criteria

- Every corrected example starts with its real host. The documented exception is `strict` and `all` for the two authorization variants, whose service rejects Strict.
- Rules in phases 1 to 3 block with the status or redirect that the rule sets.
- 480 requests with 120 at the same time all succeed.
- A missing agent answer is rejected as documented.
- README and guides name ext_authz and forwardAuth as restricted variants.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| NGINX | The examples contain the required `events` section. |
| Traefik forwardAuth | `useUnsafe: true` lets Traefik load the observer plugin, which reads the peer identity of its socket. The examples no longer narrow the request headers and keep the request method. |
| Envoy ext_authz | `allowed_headers` forwards every request header. |
| Response companion | The examples for ext_authz and forwardAuth allow 256 pending handoffs and 512 entries. The listen backlog is 1024 instead of 32, because a full backlog makes `connect()` fail at once. |
| HAProxy SPOE/SPOP | HAProxy opens at most 8 connections to the agent and queues further requests. The agent has 16 workers and 256 transactions. All profiles apply the status and redirect of a rule and answer `503` if the agent sent no decision. |
| Documentation | The connector status, the Envoy and Traefik guides, and the example notes describe the measured behavior. |

A larger worker count alone did not remove the `503` answers of the SPOE/SPOP profile. The queue in HAProxy did. The compiled defaults of the response companion stay unchanged, because they bound memory for every installation.

## Changed files

- `common/runtime/response_companion_transport.c`
- `examples/nginx/`, `examples/traefik/forwardauth/`, `examples/envoy/ext-authz/`, `examples/haproxy/`
- `README.md`, `docs/connectors/envoy.md`, `docs/connectors/traefik.md`, `connectors/traefik/README.md`, and their German versions
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only, except the NGINX examples, which use their own listen address. The hosts were Apache httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.29, Envoy 1.40.2, and Traefik 3.8.3, with libModSecurity 3.0.19. Paths, ports, and user IDs of the examples were adapted to the test machine.

| Command | Result |
| --- | --- |
| Example profiles against the real hosts with probes for phases 1 to 4, `HEAD`, `204`, and persistent connections | Phases 1 to 3 give the status or redirect of the rule in every tested profile |
| 480 requests, 120 at the same time | All `200` for Apache, NGINX, HAProxy HTX and SPOE/SPOP, Envoy ext_authz and ext_proc, and Traefik forwardAuth |
| The same load before the change | ext_authz: 130 of 480 with `503`; SPOE/SPOP: 179 to 195 of 480 with `503` |
| SPOE/SPOP with a backend that needs 0.5 seconds | 480 of 480 with 256 transactions, 322 of 480 with 64 |
| Traefik forwardAuth with `GET`, `POST`, `PUT`, and `DELETE` | The method reaches the rules; Phase 2 blocks `POST` and `PUT` |
| Traefik forwardAuth with forged URI headers | The service inspects the URI that Traefik routes |
| `make test-common-unit`, `make test-common-runtime-concurrency` | exit 0, no data race reported |
| Active inventory check and the groups `inventory`, `common`, `protocol`, `nginx`, `haproxy`, `envoy`, and `traefik` | exit 0 |
| `make check-connector-config-reference`, `check-bilingual-docs`, `check-doc-links`, `check-variable-documentation`, `check-test-matrix` | exit 0 |
| `gitleaks` for the commit | no leaks found |

## Security impact

More request headers reach the local authorization services, including cookies and credentials. The services listen on loopback only, and the guides say so. In return, rules on these headers now take effect. `useUnsafe` applies only to the observer plugin of this repository. The SPOE/SPOP examples reject a request without an agent decision.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- ext_authz and forwardAuth do not support Strict, and they inspect request bodies only up to the configured limit.
- The example rule files still use `IncludeOptional`, which libModSecurity 3.0.19 rejects. The option reference in the Framework must accept a replacement first.
- The compatibility examples for SPOE were checked for syntax only.

## Remaining risks

An installation that copied the old examples keeps their limits until its operator adopts the changes.

## Checks not run and rationale

- Host and runtime campaigns: they need a separate authorization.
- RTK and the local Sonar secrets scan: the tools are not available in this environment.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
