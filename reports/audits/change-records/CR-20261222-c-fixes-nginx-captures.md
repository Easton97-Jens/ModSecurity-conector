# Change Record: CR-20261222-c-fixes-nginx-captures

**Language:** English | [Deutsch](CR-20261222-c-fixes-nginx-captures.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-c-fixes-nginx-captures |
| Date (UTC) | 2026-12-22 |
| Base revision | `3e7f3cd32bb6f14128ba62a3bc4f94a7528e3ce4` |

## Motivation and problem statement

The local review identified stale rule-load diagnostics, decision text that could outlive failed transaction creation, and an oversized NGINX request URI reported as an internal error. Current upstream `master` also contains PR #460, which prevents evaluation of a transaction ID from changing numbered regex captures used later in request handling.

Apache also returned an internal error when its host admitted a URI above the Common metadata capacity.

## Acceptance criteria

- A rule backend failure has a fresh diagnostic. Backend-specific errors and successful load statistics remain available.
- A failed native begin releases the transaction and returns an error decision with stable text. A normal native decision retains its behavior.
- NGINX accepts the 16,383-byte URI control and returns `414` for a 16,384-byte URI at the Common metadata boundary. The event is classified as `MSCONN_EVENT_PROTOCOL_ERROR`.
- Numbered captures still resolve to the original location match after the configured transaction ID evaluates a regex-backed variable.
- Apache returns `414` for the same URI boundary and records one protocol error event without the oversized URI.

## Implementation decision and rationale

Reset the error before each inline or file backend call. Use `MSCONNECTOR_ERROR_RULE_LOAD_FAILED` when the backend returns failure without an error code. Reinitialize the native decision before destroying the failed transaction and keep the original `msconnector_error` for diagnostics. Check the URI length at the canonical metadata boundary so earlier NGINX validation and interventions keep their order.

Port PR #460 from upstream `a09a58221eff802d6afd61665fa248cc20a74152` with the Parent transaction ID validation. Preserve the active regex offsets in a full-capacity request-pool vector, then restore request capture state after evaluation. [Upstream PR #460](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/460)

Apply the equivalent URI check at the Apache request metadata boundary. Record `MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL` before returning `414`. Omit the oversized URI from the event and mark it truncated so the typed record fits in the existing sink.

## Changed files

- `common/src/rule_loader.c` and `common/runtime/msconnector_runtime_transaction.c`
- `connectors/nginx/src/ngx_http_modsecurity_access.c` and `connectors/nginx/src/ngx_http_modsecurity_module.c`
- `connectors/nginx/SOURCE_MAP.json`, `connectors/nginx/ORIGIN.md`, `connectors/nginx/ORIGIN.de.md`, `connectors/nginx/README.md` and `connectors/nginx/README.de.md`
- `CR-20261222-c-fixes-nginx-captures.md` and `CR-20261222-c-fixes-nginx-captures.de.md`
- `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c`, `docs/connectors/apache.md` and `docs/connectors/apache.de.md`

## Commands executed

- `rtk make test-common-unit` passed the plain and ASan/UBSan builds with system libModSecurity `3.0.14`.
- The run-private C17 fixture passed under ASan/UBSan. It checked the rule loader and injected an event-sink fault after a normal deny decision without inspecting freed memory.
- The NGINX `1.31.11` archive matched the Framework SHA-256. Native `./configure` and `make` with the local module passed. `rtk make check-nginx-c-standards` passed C17, C23 and C2y.
- A C++17 inclusion probe passed for `msconnector/rule_loader.h` and exposed the existing `atomic_flag` compilation error in `msconnector_runtime.h`.
- `make check-doc-links` and the Change Record structure check passed. `make check-bilingual-docs` passed in the delivery worktree with the exact Framework revision materialized.
- `rtk make check-apache-c-standards` passed C17, C23 and C2y. `apxs -c` built the module with Apache `2.4.66` and libModSecurity `3.0.14`. The isolated H1 test passed configuration, boundary, follow-up request and event checks.

## Security impact

The Common Runtime replaces pointers borrowed from the native transaction before releasing it. Failure still terminates the operation and the diagnostic error remains available. The URI limit stays at the same storage capacity. The NGINX change preserves routing expressions that use numbered captures. Transaction ID bytes continue through the existing validation.

Apache preserves the bounded protocol failure and records it without copying the oversized URI into the JSONL event.

## Runtime evidence

A local NGINX `1.31.11` process with libModSecurity `3.0.14` passed an H1 loopback test after host preflight verified `nobody:nogroup` and a free local port. Both the regex-map request and its control served the expected file and preserved its capture header. The length controls returned `200` and `414` respectively. The JSONL sink recorded one `MSCONN_EVENT_PROTOCOL_ERROR` with HTTP status `414`. The NGINX master exited with status `0`.

Apache `2.4.66` with libModSecurity `3.0.14` passed its H1 loopback test. A URI of 16,383 bytes returned `200`, 16,384 bytes returned `414`, and the ordinary follow-up returned `200`. The sink contained one truncated `MSCONN_EVENT_PROTOCOL_ERROR` with status `414` and an empty URI. The master exited with status `0`.

## Known limitations

Results apply to the selected local C changes and H1 fixture. The build used the system library instead of Framework's libModSecurity `3.0.18` pin. The upstream intake is limited to PR #460.

## Remaining risks

Upstream PR #462 and the broader engine lifecycle finding require separate review against Parent behavior. The diagnostic run does not qualify the pinned deployment profile.

The follow-up source review found distinct URI failure paths in HAProxy HTX and patched lighttpd. HAProxy's 8,192-byte snapshot cap uses the `503` technical failure path. The Common Runtime used by lighttpd maps oversized request metadata to its configured error status. These mappings remain follow-up items with no hosted evidence in this change.

## Checks not run and rationale

H2/H3 runtime, full connector matrix, pinned libModSecurity `3.0.18` integration and remote CI/SonarCloud were outside this focused local run.

## Final diff and review status

The changes are prepared on the Parent branch `codex/c-fixes-nginx-captures-20261222` for a Draft PR. Provenance for upstream PR #460 is in the NGINX source map and paired documentation.
