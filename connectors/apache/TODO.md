# Apache connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native Apache module, tested with HTTP/1.1 and HTTP/2

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page describes each open task for Apache: why it matters,
how far it is, what has to be done, and when it is finished.

## Overview of open work

| No. | Task | Priority |
| --- | --- | --- |
| 1 | [Hold the request body until Phase 2 is decided](#1-hold-the-request-body-until-phase-2-is-decided) | High |
| 2 | [Record the evidence run for Apache](#2-record-the-evidence-run-for-apache) | High |
| 3 | [Move the live test into the Framework](#3-move-the-live-test-into-the-framework) | Medium |
| 4 | [Run load tests](#4-run-load-tests) | Medium |
| 5 | [Repair or remove failing Apache test modules](#5-repair-or-remove-failing-apache-test-modules) | Medium |
| 6 | [Add capability flags for audit log and reload](#6-add-capability-flags-for-audit-log-and-reload) | Low |

## Done

Tested on 2026-12-25 on a running Apache 2.4.72 and libModSecurity 3.0.18. All
listed checks passed.

| Area | What was checked |
| --- | --- |
| Phases 1 to 4 | 237 checks in each of the modes `safe`, `strict`, and `off`: allow, deny with `403`, and redirect |
| Protocols | HTTP/1.1 and HTTP/2, each with and without TLS |
| Response sizes | Responses from 0 bytes to 16 MB; up to 64 KiB the client always sees the decision, above that the selected mode applies |
| Request bodies | `Content-Length` and chunked, slow clients, bodies over the limit, broken chunks, and both headers at once |
| Compression by the host | 63 checks. Phase 4 sees the uncompressed text, also when `mod_deflate` compresses the response. |
| OWASP CRS 4.30.0 | 24 checks: normal requests pass, attacks are blocked |
| Operation | 8 checks: audit log, reload under traffic without a failed request, refusal of a broken rules file |
| Aborted clients | 400 connections closed at different points: the host keeps running and releases its descriptors |

Code and build:

- [x] The Autotools/APXS build works with Apache development tools.
- [x] License of the imported code: Apache-2.0, recorded per file in
  [ORIGIN.md](ORIGIN.md) and `SOURCE_MAP.json`. Check each further import.

## Open tasks in detail

### 1. Hold the request body until Phase 2 is decided

**Why:** Apache forwards body parts while it reads them. The backend can
therefore receive the start of a request that Phase 2 blocks later. The other
three connectors can prevent this.

**State:** Implemented and tested on a separate branch, not part of this
revision. Its own pull request follows. The first idea is described in the
[design note](../../docs/connectors/apache-phase-gate-plan.md).

**Steps:**

- [ ] Read the complete body before the handler runs: up to 64 KiB in memory,
  more in a temporary file.
- [ ] Answer a body over `LimitRequestBody` with `413`.
- [ ] Finish Phase 2 once, and pass the body on only after it is allowed.
- [ ] Add a Framework test with a slow client that checks what the backend
  received.
- [ ] Change the README table for Apache from "No, planned" to "Yes".

**Files:** [`src/mod_security3.c`](src/mod_security3.c),
[`src/msc_filters.c`](src/msc_filters.c), new file for the hold

**Done when:** A request that Phase 2 blocks never reaches the backend, with
`Content-Length` and with chunked encoding, over HTTP/1.1 and HTTP/2. An
allowed body arrives unchanged.

### 2. Record the evidence run for Apache

**Why:** The local live tests passed, but nobody else can check them from the
repository. Only a recorded run may raise a flag to `verified`.

**State:** `make no-crs-baseline-apache` and `make evidence-check-apache` are
**NOT EXECUTED** for the current revision. `capabilities.json` therefore says
`implemented_not_asserted`.

**Steps:**

- [ ] Build the host and libModSecurity 3.0.18 from the pinned sources, in a
  clean checkout of the revision under test.
- [ ] Run `make no-crs-baseline-apache`. Exit code 77 means that a prerequisite
  is missing; it does not count as a pass.
- [ ] Run `make evidence-check-apache` on the same run ID.
- [ ] Keep the artifacts below `EVIDENCE_ROOT` and name the run ID in the
  change record.
- [ ] Set only those flags to `verified` whose case passed in this run.

**Files:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Done when:** Both commands end with exit code 0 for the same revision, and
every flag set to `verified` names the run.

### 3. Move the live test into the Framework

**Why:** The 237 checks per mode ran with a local script that is not part of
the repository. A later change can break this behavior without a failing test.

**State:** Not started. The areas of the script are listed under [Done](#done).

**Steps:**

- [ ] Turn the checks into Framework cases that all four connectors share.
- [ ] Express host differences as data, for example that Apache has no HTTP/3.
- [ ] Add a runner that starts Apache with a test backend in `safe`, `strict`,
  and `off`.
- [ ] Break one behavior on purpose and confirm that the test fails.

**Files:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Done when:** One Framework command repeats the checks, and its result is kept
as an artifact.

### 4. Run load tests

**Why:** It is not known how many parallel requests the connector handles, how
much memory it needs then, and how much time the rules add.

**State:** Only a small parallel test exists: 1200 requests, 32 at a time (one
run with the event MPM). It checks the decisions and measures no time.

**Steps:**

- [ ] Choose a load generator that supports HTTP/1.1 and HTTP/2 and record its
  version.
- [ ] Measure three setups: without the connector, with a small rule set, and
  with the OWASP CRS.
- [ ] Use 100, 1000, and 5000 parallel connections with small and with 64 KiB
  responses. A held response needs up to 64 KiB of memory, so 1000 of them need
  about 64 MiB.
- [ ] Run with the MPMs `event`, `worker`, and `prefork`. Only `event` has been
  tested so far.
- [ ] Record requests per second, latency (50 %, 95 %, 99 %), memory, open
  descriptors, and wrong decisions.

**Files:** Results: [operations and
security](../../docs/operations-and-security.md)

**Done when:** No request gets a wrong decision, memory and descriptors return
to their starting level after the load, and the numbers are documented.

### 5. Repair or remove failing Apache test modules

**Why:** Many of these modules belong to an earlier acceptance run (`i12`). A
failing test that nobody looks at hides real errors.

**State:** In the local run of 2026-12-25, 17 of 61 on-demand test modules with
Apache in their name failed. They failed before the latest connector changes
too. CI does not run them.

**Steps:**

- [ ] Sort each module by cause: product removed, source text changed, or
  special environment needed.
- [ ] Start with `test_apache_common_adoption` and `test_apache_process_guard`,
  because they check code that still exists.
- [ ] Repair the opt-in HTTP/2 acceptance run.
- [ ] Adapt tests of code that still exists to the current behavior, without
  weakening them.
- [ ] Delete a test only when its product no longer exists, and give the reason
  in the pull request.
- [ ] Make modules that need a special environment skip with a clear message.

**Files:** Framework:
`connector_suite/modsecurity_connector_tests/test_*apache*.py`

**Done when:** Every Apache module passes or skips with a stated reason.

### 6. Add capability flags for audit log and reload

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
| HTTP/3 to the client | Apache itself has no HTTP/3. The connector cannot add it. | `http3_downstream` and the other `http3_*` flags |
| Load rules from a URL | Switched off for security: a changed remote file would change the rules without a check. | `config_remote_rules` |
| A separate `drop` action | The connector has no separate action that closes the connection without an answer. | `drop` |
| Unpack a response that the backend has compressed | Rules see only the compressed bytes. Remove `Accept-Encoding` from the request to the backend instead. | `response_body_decompression` |
| HTTP/2 or HTTP/3 to the backend | Not built and not tested. The connector inspects the client side. | `http2_upstream`, `http3_upstream` |
