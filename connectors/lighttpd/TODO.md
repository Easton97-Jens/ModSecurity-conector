# lighttpd connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native lighttpd module for a patched host, tested with HTTP/1.1 and HTTP/2

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page describes each open task for lighttpd: why it
matters, how far it is, what has to be done, and when it is finished.

## Overview of open work

| No. | Task | Priority |
| --- | --- | --- |
| 1 | [Record the evidence run for lighttpd](#1-record-the-evidence-run-for-lighttpd) | High |
| 2 | [Move the live test into the Framework](#2-move-the-live-test-into-the-framework) | Medium |
| 3 | [Correct outdated capability entries](#3-correct-outdated-capability-entries) | Medium |
| 4 | [Run load tests](#4-run-load-tests) | Medium |
| 5 | [Repair or remove failing lighttpd test modules](#5-repair-or-remove-failing-lighttpd-test-modules) | Medium |
| 6 | [Add capability flags for audit log and reload](#6-add-capability-flags-for-audit-log-and-reload) | Low |

## Done

Tested on 2026-12-25 on a running lighttpd 1.4.85 with the connector patches
and libModSecurity 3.0.18. All listed checks passed, except that larger backend
responses stay uncompressed, as the table explains.

| Area | What was checked |
| --- | --- |
| Phases 1 to 4 | 227 checks in each of the modes `safe`, `strict`, and `off`: allow, deny with `403`, and redirect |
| Protocols | HTTP/1.1 and HTTP/2, each with and without TLS |
| Response sizes | Responses from 0 bytes to 16 MB; up to 64 KiB the client always sees the decision, above that the selected mode applies |
| Request bodies | `Content-Length` and chunked, slow clients, bodies over the limit, broken chunks, and both headers at once |
| Compression by the host | Content and decisions are correct. lighttpd compresses only a response that is already complete, so a backend response over 64 KiB can reach the client uncompressed. |
| OWASP CRS 4.30.0 | 24 checks: normal requests pass, attacks are blocked |
| Operation | 7 checks: audit log, reload under traffic without a failed request, refusal of a broken rules file |
| Aborted clients | 400 connections closed at different points: the host keeps running and releases its descriptors |

Code and build:

- [x] The patched host and the native module are built together and checked for
  a matching version.
- [x] The build can include `mod_openssl` for HTTP/2 over TLS
  (`LIGHTTPD_PATCHED_OPENSSL=1`).

## Open tasks in detail

### 1. Record the evidence run for lighttpd

**Why:** The local live tests passed, but nobody else can check them from the
repository. Only a recorded run may raise a flag to `verified`.

**State:** `make no-crs-baseline-lighttpd` and `make evidence-check-lighttpd`
are **NOT EXECUTED** for the current revision. `capabilities.json` therefore
says `implemented_not_asserted`.

**Steps:**

- [ ] Build the host and libModSecurity 3.0.18 from the pinned sources, in a
  clean checkout of the revision under test.
- [ ] Run `make no-crs-baseline-lighttpd`. Exit code 77 means that a
  prerequisite is missing; it does not count as a pass.
- [ ] Run `make evidence-check-lighttpd` on the same run ID.
- [ ] Keep the artifacts below `EVIDENCE_ROOT` and name the run ID in the
  change record.
- [ ] Set only those flags to `verified` whose case passed in this run.

**Files:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Done when:** Both commands end with exit code 0 for the same revision, and
every flag set to `verified` names the run.

### 2. Move the live test into the Framework

**Why:** The 227 checks per mode ran with a local script that is not part of
the repository. A later change can break this behavior without a failing test.

**State:** Not started. The areas of the script are listed under [Done](#done).

**Steps:**

- [ ] Turn the checks into Framework cases that all four connectors share.
- [ ] Express host differences as data, for example that Apache has no HTTP/3.
- [ ] Add a runner that starts lighttpd with a test backend in `safe`,
  `strict`, and `off`.
- [ ] Break one behavior on purpose and confirm that the test fails.

**Files:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Done when:** One Framework command repeats the checks, and its result is kept
as an artifact.

### 3. Correct outdated capability entries

**Why:** Some entries in `capabilities.json` describe an earlier module. A
reader would believe that the connector does not inspect response bodies.

**State:** Not started. Known example: the reason of `response_body_buffered`
says that the module requires `response_body_mode=none`. The module accepts
`none` and `streaming`.

**Steps:**

- [ ] Check `response_body_buffered`, `request_body_streaming`,
  `request_body_limits`, `content_type_scope`,
  `protocol_first_byte_before_response_end`, and
  `protocol_no_full_response_buffering`.
- [ ] Test each behavior on the running host before its entry changes.
- [ ] Compare the wording with the other three connectors, so that equal
  behavior has an equal entry.

**Files:** [`capabilities.json`](capabilities.json),
[`module/mod_msconnector.c`](module/mod_msconnector.c)

**Done when:** Every entry matches the module, and the manifest check of the
Framework passes.

### 4. Run load tests

**Why:** It is not known how many parallel requests the connector handles, how
much memory it needs then, and how much time the rules add.

**State:** Only a small parallel test exists: 1200 requests, 32 at a time (one
run with one server process). It checks the decisions and measures no time.

**Steps:**

- [ ] Choose a load generator that supports HTTP/1.1 and HTTP/2 and record its
  version.
- [ ] Measure three setups: without the connector, with a small rule set, and
  with the OWASP CRS.
- [ ] Use 100, 1000, and 5000 parallel connections with small and with 64 KiB
  responses. A held response needs up to 64 KiB of memory, so 1000 of them need
  about 64 MiB.
- [ ] Run with one server process and with `server.max-worker`. Rules run
  inside the event loop, so a slow rule delays every connection of that
  process.
- [ ] Record requests per second, latency (50 %, 95 %, 99 %), memory, open
  descriptors, and wrong decisions.

**Files:** Results: [operations and
security](../../docs/operations-and-security.md)

**Done when:** No request gets a wrong decision, memory and descriptors return
to their starting level after the load, and the numbers are documented.

### 5. Repair or remove failing lighttpd test modules

**Why:** Most of these modules test the separate process for an unpatched
lighttpd, which no longer exists.

**State:** In the local run of 2026-12-25, 9 of 20 on-demand test modules with
lighttpd in their name failed. They failed before the latest connector changes
too. CI does not run them.

**Steps:**

- [ ] Sort each module by cause: product removed, source text changed, or
  special environment needed.
- [ ] Delete the modules for the unpatched host, for example
  `test_lighttpd_i12_stock_capture`.
- [ ] Split `test_lighttpd_i10_adapter_errors`: four of its tests read the
  removed process, the others are still valid.
- [ ] Adapt tests of code that still exists to the current behavior, without
  weakening them.
- [ ] Delete a test only when its product no longer exists, and give the reason
  in the pull request.
- [ ] Make modules that need a special environment skip with a clear message.

**Files:** Framework:
`connector_suite/modsecurity_connector_tests/test_*lighttpd*.py`

**Done when:** Every lighttpd module passes or skips with a stated reason.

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
| HTTP/3 to the client | lighttpd itself has no HTTP/3. The connector cannot add it. | `http3_downstream` and the other `http3_*` flags |
| Load rules from a URL | Switched off for security: a changed remote file would change the rules without a check. | `config_remote_rules` |
| A separate `drop` action | The connector has no separate action that closes the connection without an answer. | `drop` |
| Unpack a response that the backend has compressed | Rules see only the compressed bytes. Remove `Accept-Encoding` from the request to the backend instead. | `response_body_decompression` |
| HTTP/2 or HTTP/3 to the backend | Not built and not tested. The connector inspects the client side. | `http2_upstream`, `http3_upstream` |
| An unpatched lighttpd | The host has no hook for request and response bodies. The connector needs its own patch. | none |

The labels `link_verified`, `minimal_runtime_smoke`, and `partial_runtime_path`
in `metadata.c` describe the build. They are no result of a canonical run.
