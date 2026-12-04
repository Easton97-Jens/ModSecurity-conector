# Change Record: CR-20261204-b5-companion-config

**Language:** English | [Deutsch](CR-20261204-b5-companion-config.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261204-b5-companion-config |
| Date (UTC) | 2026-12-04 |
| Base revision | `483e0813e8d288c899dda3144bb4f335941061bb` |

## Motivation and problem statement

Review item B5: the response-companion registry of the Envoy ext_authz and
Traefik ForwardAuth services had compile-time limits (64 pending handoffs,
128 entries) and a 30-second TTL macro in each service. An operator could not
size the registry for a host's load or shorten the lifetime of unclaimed
handoffs without rebuilding.

## Acceptance criteria

- Three Common Runtime keys select the limits and the TTL:
  `response_companion_pending_limit` and `response_companion_total_limit`
  (1 to 1024 each, pending not above total) and `response_companion_ttl`
  (1000 to 600000 ms). Without them the previous values apply: 64, 128 and
  30000 ms.
- Invalid values, and a pending limit above the total limit in either key
  order, fail the runtime configuration check.
- The registry enforces the configured limits, reports them in its statistics
  and in the bounded warning line, and never accesses storage beyond the
  compiled maximum.
- Both services apply the keys; their own TTL macros are gone.
- The configuration reference documents the keys in English and German.

## Implementation decision and rationale

- The registry storage is sized for the compiled maximum of 1024 entries.
  `pending_limit` and `total_limit` live in the registry; every loop is bounded
  by `min(total_limit, maximum)`. Both services keep the registry in static
  storage, so the larger array (about 188 KB) does not move to a stack.
- `msconnector_runtime_response_companion_registry_configure()` changes the
  limits only on an empty, running registry. It rejects out-of-range or
  inconsistent limits with `INVALID_CONFIG`, an occupied registry with
  `PHASE_SEQUENCE` and a registry that is shutting down with
  `RUNTIME_UNAVAILABLE`; the limits stay unchanged in each case.
- The services read the TTL and the limits through new runtime accessors when
  they initialize the companion. They configure the registry before the first
  handoff. The MRC1 worker limit follows the total limit plus 16 (144 with the
  defaults).
- The runtime keys follow the existing parser pattern (`assign_*` chain,
  cross-key check in `validate_runtime_limits`).
- The configuration reference comes from the Framework renderer, which learned
  the keys in a separate Framework change
  (`CR-20261204-b5-response-companion-keys` in the Framework, merged as
  `4d49db8178d8707d44a2ece8c5e9388cdc51bd2b`). This pull request inherits that
  Framework revision from `master` through the dedicated submodule update
  (#509), as required for Framework dependencies; it changes no gitlink.

## Changed files

- `common/runtime/msconnector_runtime.c`, `common/runtime/msconnector_runtime.h`
- `common/runtime/response_companion_transport.c`
- `connectors/envoy/src/envoy_ext_authz_service_main.c`,
  `connectors/envoy/src/envoy_ext_authz_response_companion.h`
- `connectors/traefik/src/traefik_forwardauth_service_main.c`,
  `connectors/traefik/src/traefik_forwardauth_response_companion.h`
- `common/tests/runtime_companion_capacity_test.c`,
  `common/tests/run-unit-tests.sh`
- `examples/common/common-connector-configuration.md` (EN/DE) and
  `reports/connector-configuration-inventory.json` (generated)
- `common/docs/transaction-phase-contract.md` (EN/DE), `common/README.md`
  (EN/DE), `docs/connectors/envoy.md` (EN/DE), `docs/connectors/traefik.md`
  (EN/DE)
- `reports/audits/change-records/CR-20261204-b5-companion-config.md` (EN/DE)

## Commands executed

- `make test-common-unit` with the pinned libModSecurity, GCC: plain and
  ASan/UBSan builds pass. The capacity test covers the default limits, the
  configured limits 3/5 and 512/1024 (the whole storage), the `configure()`
  rules and the runtime keys with their bounds.
- The Envoy ext_authz and Traefik ForwardAuth services and all Common sources
  compiled with GCC and Clang (`-std=c17 -Wall -Wextra -Werror -Wconversion`)
  and linked against the pinned libModSecurity.
- Both service binaries with `--check-config`: defaults, 8/16/5000 and
  1024/1024/600000 are valid; pending above total, a TTL of 999 and a total
  limit of 1025 are invalid.
- `ci/tools/generate-connector-config-reference.py`, then
  `make check-connector-config-reference`: pass (`common=24`) with the
  Framework change.
- Contract checks with the Framework change: `check-common-security-contract`,
  `check-common-sdk-contract`, `check-repository-architecture`,
  `check-bilingual-docs`, `check-doc-links`, `check-traefik-common-adoption`,
  `check-envoy-common-adoption`, `check-i10-{common,traefik,envoy}-callers`,
  `check-common-flow-integrity`, `check-runtime-path-policy`,
  `check-active-inventory`: pass. The first `check-i10-traefik-callers` run
  stopped with `FRAMEWORK_REVISION does not match the explicit checkout`
  because the Framework commit was made during the run; the rerun passed.
- SonarQube Cloud round 1 reported c:S107 (eight parameters) for the
  warning-line helper of the capacity test. The helper now takes the expected
  values as one `msconnector_runtime_response_companion_stats`; the unit tests
  pass again in both builds.

## Security impact

The registry stays bounded: the hard cap of 1024 limits storage and worker
count, and the configuration rejects anything outside the documented bounds.
A larger limit or TTL lets more unclaimed transactions stay in memory, which
the operator now chooses explicitly. Rejection counters and the warning line
keep carrying counts only, never request data or handles.

## Runtime evidence

The unit test drives real transactions through the public Runtime API with the
pinned libModSecurity, in plain and sanitizer builds. The service binaries
validate the new keys at startup. No served request through Envoy or Traefik
ran; the transport code is unchanged apart from the worker limit.

## Known limitations

- The registry reserves storage for 1024 entries even when the limits are
  smaller.
- The keys apply to the Envoy ext_authz and Traefik ForwardAuth services. The
  lighttpd sidecar parses them like every Common key, but has no response
  companion.

## Remaining risks

A host that sets a large total limit also raises the MRC1 worker limit (up to
1040 threads). `common/docs/transaction-phase-contract.md` states that rule.

## Checks not run and rationale

- Live Envoy and Traefik runs with response companions: the transport protocol
  and the claim path are unchanged; the registry semantics are covered by the
  unit test.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped diff was reviewed file by file before the commit. Pull request CI,
review and the SonarQube Cloud Quality Gate are read back on the pull request;
this record makes no claim about them.
