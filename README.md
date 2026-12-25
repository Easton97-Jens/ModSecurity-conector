# ModSecurity Connector

**Language:** English | [Deutsch](README.de.md)

Connect libModSecurity to Apache, NGINX, HAProxy, Envoy, Traefik, or lighttpd.
This repository supplies the host integrations, shared runtime, configuration
examples, build orchestration, and tools for checking their behavior. The
ModSecurity engine evaluates the rules; each connector supplies the host data
and translates an engine decision into an action the host can perform.

**New to the project?** Read [Getting started](docs/getting-started.md), then
choose a host in [Examples](examples/README.md). **Updating an existing setup?**
Read [Migration and current behavior](docs/migration.md) before reusing an old
configuration: connector-owned request/response body-size options have been
removed, and the standard test selection has changed.

## Connector status

This section shows what every connector can do today, where its limits are, and
what is still missing. The values were measured on 25 December 2026 with the
Safe and Strict [example bundles](examples/README.md), the test rules of the
Framework, and libModSecurity 3.0.19. They are development measurements, not
recorded runtime evidence. The [readiness report](reports/current/readiness.md)
therefore still lists every connector as `NOT EXECUTED`.

**On this page:** [Overview](#status-overview) ·
[Comparison](#status-comparison) · [Apache](#status-apache) ·
[NGINX](#status-nginx) · [HAProxy](#status-haproxy) · [Envoy](#status-envoy) ·
[Traefik](#status-traefik) · [lighttpd](#status-lighttpd) ·
[What comes next](#status-next)

### Overview <a id="status-overview"></a>

| Profile | State | What it can do | Biggest gap |
| --- | --- | --- | --- |
| `apache` | Works | Blocks in all four phases | Example rule files do not load |
| `nginx` | Works | Blocks in all four phases | Example rule files do not load |
| `haproxy-htx` | Works with limits | Blocks in phases 1 to 3; Strict also stops responses in Phase 4 | Request bodies up to 64 KiB only |
| `haproxy-spoe-spop` | Will be removed | Not measured | Replaced by `haproxy-htx` |
| `envoy-ext-proc` | Works with limits | Blocks in phases 1 to 3; Strict also answers `403` in Phase 4 | Request bodies up to 1 MiB only |
| `envoy-ext-authz` | Restricted variant | Blocks in phases 1 to 3 | No Strict; request bodies up to 4096 bytes only |
| `traefik-native-uds` | Works with limits | Blocks in phases 1 to 3 | No `403` in Phase 4 |
| `traefik-forwardauth` | Restricted variant | Blocks in phases 1 to 3 | No Strict; request bodies up to 4096 bytes only |
| `lighttpd-patched` | Works with limits | Blocks in all four phases | No HTTP/2 |
| `lighttpd-stock` | Works with limits | Blocks in all four phases | No HTTP/2; one request per connection |

### Comparison <a id="status-comparison"></a>

The table leaves out `haproxy-spoe-spop`, which will be removed, and
`traefik-forwardauth`, whose results are listed under [Traefik](#status-traefik). "Logged" means that the client receives the complete
response and the connector records the match. "Aborted" means that the transfer
ends early. A small response has at most 64 KiB.

| Behavior | Apache | NGINX | HAProxy HTX | Envoy ext_proc | Envoy ext_authz | Traefik native | lighttpd patched | lighttpd Stock |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Phase 1: rule on a request header | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks |
| Phase 2: rule on the request body | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks |
| Phase 3: rule on a response header | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks | Blocks |
| Redirect set by a rule | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Phase 4, small response, Safe | `403` | `403` | Logged | Logged | Logged | Logged | `403` | `403` |
| Phase 4, small response, Strict | `403` | `403` | Connection closed | `403` | Not available | Delivered | `403` | `403` |
| Phase 4, small streamed response, Strict | `403` | `403` | Aborted | Aborted | Not available | Aborted | `403` | `403` |
| Phase 4, 300 KB with `Content-Length`, Safe | Logged | Logged | Logged | Logged | Logged | Logged | Logged | Logged |
| Phase 4, 300 KB with `Content-Length`, Strict | Aborted | Aborted | Aborted | `403` | Not available | Delivered | Aborted | Aborted |
| Phase 4, 200 KB streamed, Strict | Aborted | Aborted | Aborted | Aborted or `403` | Not available | Aborted | Aborted | Aborted |
| Largest request body that passed | 3 MiB | 1 MiB | About 64 KiB | 1 MiB | 4096 bytes | 3 MiB | 3 MiB | 3 MiB |
| Answer to a larger request body | None measured | `413` | `503` | `500` | `503` | None measured | None measured | None measured |
| 90 / 200 request headers | Yes / `400` | Yes / Yes | Yes / `400` | Yes / closed | Yes / closed | Yes / `431` | Yes / Yes | Yes / Yes |
| 120 requests at the same time | All pass | All pass | All pass | All pass | All pass | All pass | All pass | All pass |
| Several requests per connection | Yes | Yes | Yes | Yes | Yes | Yes | Yes | No |
| HTTP/2 | Yes, if enabled | Yes, if enabled | Yes | Yes | Yes | Yes | No, `501` | No |
| Backend is down | `503` | `502` | `503` | `503` | `503` | `502` | `503` | `502` |
| ModSecurity service is down | No separate service | No separate service | No separate service | `500` | `503` | `500` | No separate service | The sidecar is the proxy |

In phases 1 and 2, a blocked request did not reach the backend in any profile.
HTTP/2 was tested without TLS. HTTP/3 was not tested.

### Apache <a id="status-apache"></a>

`apache` runs as a native module inside httpd and needs no additional service.

- **Works:** blocks in all four phases with the status or redirect that the rule
  sets. Request bodies of 3 MiB and 120 parallel requests pass.
- **Phase 4:** the module holds a response of up to 64 KiB back until the rules
  have decided. A match becomes a `403` in Safe and in Strict. Safe logs a match
  in a larger response, Strict aborts it.
- **HTTP/2:** works as soon as `mod_http2` is active. Phases 1 to 4 block as
  over HTTP/1.1.
- **Limits:** httpd itself rejects more than 100 request headers with `400`.
- **Gaps:** the example rule files use `IncludeOptional`, which libModSecurity
  3.0.19 rejects.

[Guide](docs/connectors/apache.md) · [Examples](examples/apache/README.md) ·
[Open tasks](connectors/apache/TODO.md)

### NGINX <a id="status-nginx"></a>

`nginx` runs as a dynamic module inside NGINX and needs no additional service.

- **Works:** blocks in all four phases with the status or redirect that the rule
  sets. 200 request headers and 120 parallel requests pass.
- **Phase 4:** the module holds a response of up to 64 KiB back until the rules
  have decided. A match becomes a `403` in Safe and in Strict. Safe logs a match
  in a larger response, Strict aborts it.
- **HTTP/2:** works with `http2 on`. Phases 1 to 4 block as over HTTP/1.1.
- **Limits:** NGINX rejects request bodies above 1 MiB with `413` unless
  `client_max_body_size` is raised. This limit belongs to NGINX, not to the
  connector.
- **Gaps:** the example rule files use `IncludeOptional`, which libModSecurity
  3.0.19 rejects.

[Guide](docs/connectors/nginx.md) · [Examples](examples/nginx/README.md) ·
[Open tasks](connectors/nginx/TODO.md)

### HAProxy <a id="status-haproxy"></a>

`haproxy-htx` runs as a native filter inside HAProxy. It needs the patched
HAProxy build from this repository, but no additional service.

- **Works:** blocks in phases 1 to 3 with the status or redirect that the rule
  sets. 120 parallel requests pass. HTTP/2 works, and phases 1 to 3 block as
  over HTTP/1.1.
- **Phase 4:** Safe logs the match and delivers the response. Strict closes the
  connection of a small response and aborts a larger one.
- **Limits:** the filter holds a request until Phase 2 has decided. The request
  must therefore fit into the HAProxy buffer, which is 64 KiB in the examples
  (`tune.bufsize`). Larger request bodies get `503`. HAProxy itself rejects more
  than about 100 request headers with `400`.
- **Gaps:** the examples do not set an event file, so matches appear only in the
  HAProxy log. The filter option `events-file` adds one.

`haproxy-spoe-spop` uses an external agent and additionally needs the native
filter for the response phases. It will be removed, because `haproxy-htx` covers
all four phases without an agent. Do not use it for new installations.

[Guide](docs/connectors/haproxy.md) · [Examples](examples/haproxy/README.md) ·
[Open tasks](connectors/haproxy/TODO.md)

### Envoy <a id="status-envoy"></a>

`envoy-ext-proc` sends requests and responses to a local gRPC service that
evaluates the rules. It is the recommended profile for Envoy.

- **Works:** blocks in phases 1 to 3 with the status or redirect that the rule
  sets. 120 parallel requests pass. HTTP/2 works, and phases 1 to 3 block as
  over HTTP/1.1.
- **Phase 4:** Safe logs the match and delivers the response. Strict answers with
  `403`, even for a response of 300 KB. It aborts a response that the client is
  already receiving.
- **Limits:** request bodies above 1 MiB get `500`. A header value of 7000 bytes
  passes, a value of 12,000 bytes gets `500`. Envoy itself closes the connection
  at more than 100 request headers. A response above `SecResponseBodyLimit` with
  the action `Reject` is cut off; other requests continue.
- **On failure:** if the service is down, clients get `500`.

`envoy-ext-authz` is a **restricted variant**: it has no Strict and inspects only
small request bodies. Use `envoy-ext-proc` when all profiles must behave the same.
It asks an authorization service before it forwards a request. A second service,
the response observer, checks phases 3 and 4.

- **Works:** blocks in phases 1 to 3 with the status or redirect that the rule
  sets. HTTP/2 works, and 120 parallel requests pass. The service accepts 128 connections at the same time;
  `--max-connections` allows up to 1024.
- **Phase 4:** Safe logs the match and delivers the response. The service does not
  support Strict and does not start with it.
- **Limits:** the rules see only the request headers that Envoy forwards. The
  examples forward all of them with `allowed_headers`. Request bodies above
  4096 bytes get `503` until `max_request_bytes` is raised.
- **On failure:** if the service is down, clients get `503`.

[Guide](docs/connectors/envoy.md) · [Examples](examples/envoy/README.md) ·
[Open tasks](connectors/envoy/TODO.md)

### Traefik <a id="status-traefik"></a>

`traefik-native-uds` consists of a Traefik plugin and a local service that
evaluates the rules. Both communicate over a private Unix socket. It is the
recommended profile for Traefik.

- **Works:** blocks in phases 1 to 3 with the status or redirect that the rule
  sets. Request bodies of 3 MiB and 120 parallel requests pass. HTTP/2 works, and
  phases 1 to 3 block as over HTTP/1.1.
- **Phase 4:** Safe logs the match and delivers the response. Strict aborts a
  streamed response, but still delivers a response with a `Content-Length` over
  HTTP/1.1.
- **Limits:** the plugin and the service each handle 128 requests at the same
  time. Further requests get `500` or `503`. Raise both limits together with
  `maxHeldRequests` and `--max-workers`. More than 100 request headers get `431`,
  and a header value of 12,000 bytes gets `500`.
- **On failure:** if the service is down, clients get `500`.

`traefik-forwardauth` is a **restricted variant**: it has no Strict and inspects
only small request bodies. Use `traefik-native-uds` when all profiles must behave
the same. It asks an authorization service before Traefik forwards a request. The
response observer plugin checks phases 3 and 4.

- **Works:** blocks in phases 1 to 3 with the status or redirect that the rule
  sets. 120 parallel requests pass.
- **Phase 4:** Safe logs the match and delivers the response. The service does not
  support Strict and does not start with it.
- **Limits:** request bodies above 4096 bytes get `401` until `maxBodySize` is
  raised. 200 request headers get `431`, and a header value of 12,000 bytes gets
  `413`.
- **On failure:** if the service is down, clients get `500`.

[Guide](docs/connectors/traefik.md) · [Examples](examples/traefik/README.md) ·
[Open tasks](connectors/traefik/TODO.md)

### lighttpd <a id="status-lighttpd"></a>

`lighttpd-patched` runs as a module inside lighttpd. It needs the patched
lighttpd build from this repository, but no additional service.

- **Works:** blocks in all four phases with the status or redirect that the rule
  sets. Request bodies of 3 MiB and 120 parallel requests pass.
- **Phase 4:** the module holds a response of up to 64 KiB back until the rules
  have decided. A match becomes a `403` in Safe and in Strict. Safe logs a match
  in a larger response, Strict aborts it.
- **Limits:** HTTP/1.1 only. If HTTP/2 is active in lighttpd, those requests get
  `501`.

`lighttpd-stock` works with an unmodified lighttpd. A separate sidecar process
receives the requests, evaluates the rules, and forwards allowed requests.

- **Works:** blocks in all four phases with the status or redirect that the rule
  sets. Request bodies of 3 MiB and 120 parallel requests pass.
- **Phase 4:** the sidecar holds a response of up to 64 KiB back until the rules
  have decided. A match becomes a `403` in Safe and in Strict. Safe logs a match
  in a larger response, Strict aborts it.
- **Limits:** the sidecar handles 128 requests at the same time and answers further
  ones with `503`; `--max-connections` allows up to 1024. It speaks HTTP/1.1 only
  and closes the connection after every response.

[Guide](docs/connectors/lighttpd.md) ·
[Examples](examples/lighttpd/README.md) ·
[Open tasks](connectors/lighttpd/TODO.md)

### What comes next <a id="status-next"></a>

| Goal | State |
| --- | --- |
| Hold responses of up to 64 KiB and answer with `403` when Phase 4 rejects them | Done for Apache, NGINX, and both lighttpd profiles; in development for HAProxy; planned for Envoy and Traefik |
| Strict also stops larger responses with a `Content-Length` | Done for all profiles with Strict except `traefik-native-uds`, where it is planned |
| Remove `haproxy-spoe-spop` | In development |
| More parallel requests | Done: every measured profile answers 120 parallel requests |
| Correct the examples | Done for `traefik-forwardauth`, `envoy-ext-authz`, and NGINX; planned for the rule files |
| HTTP/2 for lighttpd; HTTP/3 for NGINX, HAProxy, Envoy, and Traefik | Planned; Apache httpd and lighttpd do not support HTTP/3 |
| Recorded runtime evidence for every connector | Planned |

## Choose a host and profile

There are six host families and ten logical connector profiles. A profile is a
particular integration topology, not a guarantee that every protocol or late
intervention is supported.

| Host family | Logical profiles | Where to begin |
| --- | --- | --- |
| Apache | `apache` | [Guide](docs/connectors/apache.md) / [Examples](examples/apache/README.md) |
| NGINX | `nginx` | [Guide](docs/connectors/nginx.md) / [Examples](examples/nginx/README.md) |
| HAProxy | `haproxy-htx`, `haproxy-spoe-spop` | [Guide](docs/connectors/haproxy.md) / [Examples](examples/haproxy/README.md) |
| Envoy | `envoy-ext-proc`, `envoy-ext-authz` | [Guide](docs/connectors/envoy.md) / [Examples](examples/envoy/README.md) |
| Traefik | `traefik-native-uds`, `traefik-forwardauth` | [Guide](docs/connectors/traefik.md) / [Examples](examples/traefik/README.md) |
| lighttpd | `lighttpd-patched`, `lighttpd-stock` | [Guide](docs/connectors/lighttpd.md) / [Examples](examples/lighttpd/README.md) |

Direct/native routes and authorization routes are not interchangeable.
SPOE/SPOP, ext_authz, and forwardAuth need their documented response companion
or observer for response phases. That companion does not remove the request
sampling/buffering limits of the authorization route. Patched-native lighttpd
and its Stock sidecar are separate solutions, not fallback modes.

The [connector index](docs/connectors/README.md) distinguishes logical profile
IDs, root lifecycle profile names, and recorded integration modes. See the
[body-inspection matrix](docs/body-inspection-review-matrix.md) for the actual
boundaries of all ten profiles.

## Quick start

Use Git, Make, and the prerequisites documented in the [build guide](docs/build/README.md).
Toolchain and Framework revisions are selected by the checked-in
[version-pin contract](docs/reference/version-pins.md), not by the newest
version available on the machine.

```sh
git clone --recurse-submodules https://github.com/Easton97-Jens/ModSecurity-conector.git
cd ModSecurity-conector
make check-framework
make check-active-inventory
make quick-check
```

For an existing clone without its submodules, first run
`git submodule update --init --recursive`. `FRAMEWORK_ROOT` normally points to
`modules/ModSecurity-test-Framework`; only override it with a trusted matching
checkout.

`make check-active-inventory` validates the complete selected test inventory
without starting tests. `make quick-check` runs static checks and admitted
functional subsets. Neither command qualifies every host/profile for deployment.
`make test` executes the active selection and needs its real compiler, SDK, and
host prerequisites. Missing prerequisites must not be disguised as a pass.

## Commands by task

Run commands from the repository root. The root `Makefile` is the command
reference; the linked guides describe prerequisites and outputs.

| Task | Command or guide | What the result establishes |
| --- | --- | --- |
| Check the checkout | `make quick-check` | Static contracts and the selected functional subsets |
| Check test selection without execution | `make check-active-inventory` | Admission of the complete active inventory |
| Run the standard test selection | `make test` | Results for the cases actually selected and executed |
| Build a selected integration | `make build-nginx` | Build success for that route, not traffic behavior |
| Validate host configuration | `make check-config-apache` | Configuration loading, not P1–P4 runtime proof |
| Check documentation pairing and links | `make check-bilingual-docs` / `make check-doc-links` | Documentation consistency |
| Interpret a recorded run | [Testing and evidence](docs/testing-and-evidence.md) | The exact profile, rules, run ID, artifacts, and limitations |

Normal local and CI tests use one authority:
[config/testing/active-cases.json](modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json). The
100-case core ceiling and the separately authorized guarded offline Python
exception are distinct counts; the exception does not add connector E2E cases.
Use the inventory and its admission output for the selected counts instead of
assuming a command name means complete coverage.

Full-lifecycle campaigns are specialist work, not the default next step. They
require a separate current authorization and `ON_DEMAND_TESTS=1`. The flag is
not a general bypass and does not reopen closed I12 work. Protected NGINX host
checks retain their separately controlled exact-head execution boundary.

## Body inspection and Phase 4

| Phase | Data supplied to the engine |
| --- | --- |
| P1 | Request headers |
| P2 | Request body |
| P3 | Response headers |
| P4 | Response body |

**Body inspection limits belong to libModSecurity.** Configure request policy
with `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, and
`SecRequestBodyLimitAction`; configure response policy with
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. Access and response
MIME selection also remain engine settings. Omitted engine directives retain
native engine semantics; the connector must not inject replacement defaults
or truncate input to a connector-selected inspection prefix.

| Phase-4 mode | Meaning | Does not mean |
| --- | --- | --- |
| `off` | Native intervention/error handling without the additional Safe/Strict late-action policy | The engine or response inspection is disabled |
| `safe` | The supported conservative handling of a decision after response output has started | Native Reject results or genuine processing errors may be ignored |
| `strict` | The supported strict late action of the selected host/profile | Every profile can abort an already-started response |

`all` is an example layout, not a fourth Phase-4 mode. A strict configuration
can be rejected at startup when the profile lacks the required host action.
Modes never choose a body-size limit or an engine limit action.

Old settings such as `request_body_limit`, `response_body_limit`,
`body_limit_action`, and `modsecurity_phase4_body_limit` are removed, not
silently accepted compatibility controls. Follow the [migration guide](docs/migration.md)
and the authoritative [body-limit ownership contract](docs/phase4-mode-budget.md).
Working buffers, individual frames/messages, metadata, timeouts, file checks,
and the documented host authorization ceilings remain separate safety limits.

## Repository map

| Path | What belongs here |
| --- | --- |
| `common/` | Connector-neutral runtime contracts and shared support |
| `connectors/` | Host-specific source, integration, metadata, and harnesses |
| `docs/` | User guides, architecture, contracts, operations, and references |
| `examples/` | Host/profile configurations to adapt and validate |
| `ci/` and `tests/` | Parent checks, orchestration, and regression coverage |
| `reports/` | Run-scoped reports, current summaries, and historical records |
| `licenses/` | External origins, source bases, and retained upstream notices |
| `modules/ModSecurity-test-Framework/` | Independent Framework submodule with reusable cases, schemas, runners, and normalizers |

Keep generated build, cache, runtime, logs, and evidence outside the checkout.
Use documented paths such as `BUILD_ROOT` and `EVIDENCE_ROOT` and non-secret,
filesystem-safe run IDs. Never put credentials or sensitive traffic bodies in
versioned examples or review artifacts.

## Results, security, and provenance

A successful build, configuration load, capability declaration, smoke, or
scanner proves only its own scope. This README does not claim production
readiness, CRS completeness, full HTTP/2 or HTTP/3 coverage, a complete matrix,
or strict behavior for all profiles. Consult [Reports](reports/README.md)
for the recorded run and [Operations and security](docs/operations-and-security.md)
for deployment decisions. Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

### License

Project-owned material is licensed under the [Apache License, Version 2.0](LICENSE).
Third-party material is subject to its applicable license terms. The
[third-party notices](licenses/README.md) document upstream sources, local
adaptations, and retained notices. See the relevant `ORIGIN.md` and
`SOURCE_MAP.json` files for file-level provenance.

## Documentation

Start at the [documentation index](docs/README.md). It links the current
configuration and body-inspection contracts, compiler guides, active testing,
version pins, CI/Sonar analysis, evidence closeouts, and operational guidance.
English and German companions are maintained together. Generated references
must be changed through their source/generator, not edited in isolation.
