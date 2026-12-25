# ModSecurity Connector

**Language:** English | [Deutsch](README.de.md)

Connect libModSecurity directly to Apache, NGINX, HAProxy, and lighttpd.
This repository supplies C/C++ host integrations, shared runtime,
configuration examples, build orchestration, and tools for checking their
behavior. The engine evaluates rules; each native connector supplies host
data and translates an engine decision into a host action.

## Status of each connector

As of 2026-12-25. All four connectors passed the local live tests: Phases 1 to
4, the three Phase 4 modes, and the OWASP CRS. None of them is approved for
production use yet. [ADR-006](docs/decisions/ADR-006-production-readiness-criteria.md)
lists the criteria that a connector must meet first.

| Connector | Status | Tested host and protocols | Next open work |
| --- | --- | --- | --- |
| Apache | Works | 2.4.72: HTTP/1.1, HTTP/2 | Only the work listed below for all four ([TODO](connectors/apache/TODO.md)) |
| NGINX | Works | 1.31.11: HTTP/1.1, HTTP/2, HTTP/3 | Run the HTTP/2 and HTTP/3 tests through the Framework ([TODO](connectors/nginx/TODO.md)) |
| HAProxy | Works, needs the patched build | 3.2.28: HTTP/1.1, HTTP/2, HTTP/3 | Accept rules directly in the HAProxy configuration ([TODO](connectors/haproxy/TODO.md)) |
| lighttpd | Works, needs the patched build | 1.4.85: HTTP/1.1, HTTP/2 | Only the work listed below for all four ([TODO](connectors/lighttpd/TODO.md)) |

Missing for all four: a recorded evidence run, load tests, and capability flags
for audit log and reload. The section
[What each connector can do](#what-each-connector-can-do) lists the details.

**New to the project?** Read [Getting started](docs/getting-started.md), then
choose a host in [Examples](examples/README.md). For an existing installation,
read [Migration](docs/migration.md) before reusing its configuration.

## Choose a native host integration

| Host | Retained profile | Integration |
| --- | --- | --- |
| Apache | `apache` | [Native HTTPD module](docs/connectors/apache.md) |
| NGINX | `nginx` | [Native NGINX HTTP module](docs/connectors/nginx.md) |
| HAProxy | `haproxy-htx` | [HTX filter compiled into a patched host](docs/connectors/haproxy.md) |
| lighttpd | `lighttpd-patched` | [Native module built with the patched host](docs/connectors/lighttpd.md) |

The [connector index](docs/connectors/README.md) records each route's build
boundary. Source presence and build success do not establish host runtime
behavior; consult the [body-inspection matrix](docs/body-inspection-review-matrix.md)
and current run evidence for such claims.

## What each connector can do

As of 2026-12-25. All four connectors were tested on a running host with
libModSecurity 3.0.18. "Yes" means that the test passed in the modes `safe`,
`strict`, and `off`.

| Capability | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| Tested host version | 2.4.72 | 1.31.11 | 3.2.28, patched build | 1.4.85, patched build |
| Allow, deny, and redirect in Phases 1 to 4 | Yes | Yes | Yes | Yes |
| [Responses up to 64 KiB wait for Phase 4](docs/phase4-response-result.md) | Yes | Yes | Yes, with `tune.bufsize 81920` | Yes |
| A late match is logged (`safe`) or cuts off the response (`strict`, `off`) | Yes | Yes | Yes | Yes |
| The backend gets the request body only after Phase 2 | [Yes](connectors/apache/README.md#request-body-hold) | Yes | Yes, with [two settings](connectors/haproxy/README.md#phase-4-result-by-response-type) | Yes |
| [HTTP/2](docs/protocol-parity.md) with and without TLS | Yes | Yes | Yes | Yes; TLS needs a build option |
| [HTTP/3](docs/protocol-parity.md) | The host has none | Yes | Yes, with a build option | The host has none |
| Response compression by the host (gzip) | Yes | Yes | Yes | Yes; backend responses over 64 KiB can stay uncompressed |
| OWASP CRS 4.30.0 | Yes | Yes | Yes | Yes |
| Audit log, and reload without a failed request | Yes | Yes | Yes | Yes |
| The host refuses to start or reload with a broken rules file | Yes | Yes | Yes | Yes |
| Open work | [TODO](connectors/apache/TODO.md) | [TODO](connectors/nginx/TODO.md) | [TODO](connectors/haproxy/TODO.md) | [TODO](connectors/lighttpd/TODO.md) |

Not covered on any host:

- Rules do not see the text of a response that the backend has already
  compressed. Remove `Accept-Encoding` from the request to the backend and let
  the host compress.
- Loading rules from a URL is switched off.
- These were local tests. There is no signed evidence run, no load test, and no
  approval for production use. The capability files therefore say
  `implemented_not_asserted`, not `verified`.

The hosts prepare a request differently before the rules see it. The
[connector index](docs/connectors/README.md#what-rules-see) lists the
differences.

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
