# HAProxy connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native HAProxy HTX filter, tested with HTTP/1.1, HTTP/2, and HTTP/3

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page describes each open task for HAProxy: why it
matters, how far it is, what has to be done, and when it is finished.

## Overview of open work

| No. | Task | Priority |
| --- | --- | --- |
| 1 | [Remove the companion path](#1-remove-the-companion-path) | High |
| 2 | [Record the evidence run for HAProxy](#2-record-the-evidence-run-for-haproxy) | High |
| 3 | [Accept rules directly in the HAProxy configuration](#3-accept-rules-directly-in-the-haproxy-configuration) | Medium |
| 4 | [Move the live test into the Framework](#4-move-the-live-test-into-the-framework) | Medium |
| 5 | [Repair the opt-in HTTP/2 acceptance run](#5-repair-the-opt-in-http2-acceptance-run) | Medium |
| 6 | [Run load tests](#6-run-load-tests) | Medium |
| 7 | [Repair or remove failing HAProxy test modules](#7-repair-or-remove-failing-haproxy-test-modules) | Medium |
| 8 | [Correct an outdated capability reason](#8-correct-an-outdated-capability-reason) | Low |
| 9 | [Add capability flags for audit log and reload](#9-add-capability-flags-for-audit-log-and-reload) | Low |

## Done

Tested on 2026-12-25 on a running HAProxy 3.2.28 with the HTX overlay and
libModSecurity 3.0.18. All listed checks passed.

| Area | What was checked |
| --- | --- |
| Phases 1 to 4 | 171 checks in each of the modes `safe`, `strict`, and `off`: allow, deny with `403`, and redirect |
| Protocols | HTTP/1.1 and HTTP/2, each with and without TLS, and HTTP/3 (216 checks with HTTP/3) |
| Response sizes | Responses from 0 bytes to 16 MB; up to 64 KiB the client always sees the decision, above that the selected mode applies |
| Request bodies | `Content-Length` and chunked, slow clients, bodies over the limit, broken chunks, and both headers at once |
| Compression by the host | 40 checks. Phase 4 sees the uncompressed text when the filter stands before `filter compression`. |
| OWASP CRS 4.30.0 | 24 checks: normal requests pass, attacks are blocked |
| Operation | 8 checks: audit log, reload under traffic without a failed request, refusal of a broken rules file |
| Aborted clients | 400 connections closed at different points: the host keeps running and releases its descriptors |

Code and build:

- [x] The version-checked HTX overlay and the libModSecurity binding are the
  only product path in the host.
- [x] `haproxy -c` loads the rules file and reports a broken rule.

## Open tasks in detail

### 1. Remove the companion path

**Why:** The option `response-companion-socket` connects the filter to an
external agent. This agent no longer exists, so the path cannot be used and
only adds code that must be maintained.

**State:** Prepared on a separate branch, not part of this revision. All four
connectors were built and tested without this code.

**Steps:**

- [ ] Make the Framework tests independent of the companion path.
- [ ] Remove the four options `response-companion-socket`, `-timeout-ms`,
  `-uid`, and `-gid`.
- [ ] Remove the transport and client code in `common/runtime/` and the three
  `response_companion_*` settings.
- [ ] List the removed settings in the [migration
  guide](../../docs/migration.md).
- [ ] Delete the companion tests from the Framework last.

**Files:** [`htx-overlay/`](htx-overlay/), [`src/`](src/),
[`common/runtime/`](../../common/runtime/)

**Done when:** No product file mentions the companion, HAProxy rejects the old
options with a clear message, and all four connectors build and pass the live
test.

### 2. Record the evidence run for HAProxy

**Why:** The local live tests passed, but nobody else can check them from the
repository. Only a recorded run may raise a flag to `verified`.

**State:** `make no-crs-baseline-haproxy` and `make evidence-check-haproxy` are
**NOT EXECUTED** for the current revision. `capabilities.json` therefore says
`implemented_not_asserted`.

**Steps:**

- [ ] Build the host and libModSecurity 3.0.18 from the pinned sources, in a
  clean checkout of the revision under test.
- [ ] Run `make no-crs-baseline-haproxy`. Exit code 77 means that a
  prerequisite is missing; it does not count as a pass.
- [ ] Run `make evidence-check-haproxy` on the same run ID.
- [ ] Keep the artifacts below `EVIDENCE_ROOT` and name the run ID in the
  change record.
- [ ] Set only those flags to `verified` whose case passed in this run.

**Files:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Done when:** Both commands end with exit code 0 for the same revision, and
every flag set to `verified` names the run.

### 3. Accept rules directly in the HAProxy configuration

**Why:** Apache and NGINX accept a rule in the server configuration. HAProxy
only reads the file named by `rules-file`, so even one extra rule needs a file.

**State:** Not started. The binding can already load rule text; the filter has
no option for it. The flag `config_inline_rules` says `not_implemented`.

**Steps:**

- [ ] Add an option such as `rules '<rule>'` to the filter line and allow it
  more than once.
- [ ] Define the order when `rules-file` and `rules` are both set, and document
  it.
- [ ] Report a broken rule in `haproxy -c` with file and line of the
  configuration.
- [ ] Test quoting, a comma, and a `%` inside a rule, because HAProxy treats
  some characters specially.
- [ ] Update the [example configuration](../../examples/README.md) and the
  flag.

**Files:**
[`htx-overlay/haproxy_modsecurity_htx_filter.c`](htx-overlay/haproxy_modsecurity_htx_filter.c),
[`src/haproxy_modsecurity_binding.c`](src/haproxy_modsecurity_binding.c)

**Done when:** A rule in the filter line blocks a request in the live test, and
a broken rule stops `haproxy -c`.

### 4. Move the live test into the Framework

**Why:** The 171 checks per mode ran with a local script that is not part of
the repository. A later change can break this behavior without a failing test.

**State:** Not started. The areas of the script are listed under [Done](#done).

**Steps:**

- [ ] Turn the checks into Framework cases that all four connectors share.
- [ ] Express host differences as data, for example that Apache has no HTTP/3.
- [ ] Add a runner that starts HAProxy with a test backend in `safe`, `strict`,
  and `off`.
- [ ] Break one behavior on purpose and confirm that the test fails.

**Files:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Done when:** One Framework command repeats the checks, and its result is kept
as an artifact.

### 5. Repair the opt-in HTTP/2 acceptance run

**Why:** This Framework run checks HTTP/2 frame by frame. It cannot start at
the moment, so a fault in single frames could go unnoticed.

**State:** Broken. `haproxy_h2_acceptance.py` imports two helper functions from
the Envoy adapter, which has been removed.

**Steps:**

- [ ] Move `load_json` and `read_text` into a shared Framework module.
- [ ] Adapt the build script `prepare-haproxy-h2-test-build.py` to the current
  overlay.
- [ ] Run all scenarios, including multiplexing and a stream reset.

**Files:** Framework:
`connector_suite/adapters/haproxy/harness/haproxy_h2_acceptance.py`,
`ci/provisioning/prepare-haproxy-h2-test-build.py`

**Done when:** The run ends with exit code 0 against the current overlay build.

### 6. Run load tests

**Why:** It is not known how many parallel requests the connector handles, how
much memory it needs then, and how much time the rules add.

**State:** Only a small parallel test exists: 1200 requests, 32 at a time (one
run with the default thread settings). It checks the decisions and measures no
time.

**Steps:**

- [ ] Choose a load generator that supports HTTP/1.1 and HTTP/2 and record its
  version.
- [ ] Measure three setups: without the connector, with a small rule set, and
  with the OWASP CRS.
- [ ] Use 100, 1000, and 5000 parallel connections with small and with 64 KiB
  responses. A held response needs up to 64 KiB of memory, so 1000 of them need
  about 64 MiB.
- [ ] Measure the memory with `tune.bufsize 81920`. This value applies to every
  connection buffer, not only to held responses.
- [ ] Record requests per second, latency (50 %, 95 %, 99 %), memory, open
  descriptors, and wrong decisions.

**Files:** Results: [operations and
security](../../docs/operations-and-security.md)

**Done when:** No request gets a wrong decision, memory and descriptors return
to their starting level after the load, and the numbers are documented.

### 7. Repair or remove failing HAProxy test modules

**Why:** Many of these modules test the external SPOP agent, which no longer
exists. They hide the failures that matter.

**State:** In the local run of 2026-12-25, 29 of 50 on-demand test modules with
HAProxy in their name failed. They failed before the latest connector changes
too. CI does not run them.

**Steps:**

- [ ] Sort each module by cause: product removed, source text changed, or
  special environment needed.
- [ ] Delete the SPOP modules, for example `test_haproxy_spop_h1_dispatch`,
  together with their fixtures.
- [ ] Adapt tests of code that still exists to the current behavior, without
  weakening them.
- [ ] Delete a test only when its product no longer exists, and give the reason
  in the pull request.
- [ ] Make modules that need a special environment skip with a clear message.

**Files:** Framework:
`connector_suite/modsecurity_connector_tests/test_*haproxy*.py`

**Done when:** Every HAProxy module passes or skips with a stated reason.

### 8. Correct an outdated capability reason

**Why:** The reason of `content_type_scope` still describes an experimental
branch for response samples. Phase 4 now works differently.

**State:** Not started.

**Steps:**

- [ ] Test `SecResponseBodyMimeType` with a listed and with an unlisted content
  type.
- [ ] Set state and reason according to the result.

**Files:** [`capabilities.json`](capabilities.json)

**Done when:** State and reason describe the current filter.

### 9. Add capability flags for audit log and reload

**Why:** Both work in the live test, but `capabilities.json` cannot say so,
because no flag exists for them.

**State:** Not started. The list of allowed flags belongs to the Framework, so
the Framework change comes first.

**Steps:**

- [ ] Add two flags to the schema and the catalog check of the Framework, for
  example `audit_log` and `config_reload`.
- [ ] Add one case for each flag: an audit entry with the rule ID, and a reload
  under traffic without a failed request.
- [ ] Update the Framework submodule through the `Update submodules` workflow.
- [ ] Declare both flags in the `capabilities.json` of all four connectors.

**Files:** [`capabilities.json`](capabilities.json); Framework:
`tests/schemas/no-crs-baseline/capability-manifest.schema.json`,
`tests/cases/no-crs-baseline/catalog.json`,
`ci/checks/catalog/no_crs_baseline.py`

**Done when:** The manifest check accepts both flags, and all four connectors
declare them.

## Not planned

These points are known limits, not open tasks. The last column names the flag
in `capabilities.json`.

| Point | Reason | Flag |
| --- | --- | --- |
| Load rules from a URL | Switched off for security: a changed remote file would change the rules without a check. | `config_remote_rules` |
| A separate `drop` action | The connector has no separate action that closes the connection without an answer. | `drop` |
| Unpack a response that the backend has compressed | Rules see only the compressed bytes. Remove `Accept-Encoding` from the request to the backend instead. | `response_body_decompression` |
| HTTP/2 or HTTP/3 to the backend | Not built and not tested. The connector inspects the client side. | `http2_upstream`, `http3_upstream` |
