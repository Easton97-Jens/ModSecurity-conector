# Change Record: CR-20261211-nginx-upstream-runtime-dec11

**Language:** English | [Deutsch](CR-20261211-nginx-upstream-runtime-dec11.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-nginx-upstream-runtime-dec11 |
| Date (UTC) | 2026-12-11 |
| Base revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation and problem statement

The December upstream changes improve NGINX request-phase coverage and response-header fidelity. The Parent lacked a precontent request-inspection path, a few terminal-header projections, and initialization of a redirect header link.

## Acceptance criteria

A precontent fallback uses the same native request phases and retains the transaction on asynchronous body reads. It passes a terminal result to the precontent phase and allows subsequent handlers to run after successful inspection. The projected response headers follow the selected NGINX protocol.

## Implementation decision and rationale

Use the main-request precontent fallback from upstream #442 with the existing Parent request and cleanup boundaries. Port the HTTP 204 and HTTP/0.9 projections from #414 and #417, the server build string from #416, and the `Location` link initialization from #428.

## Changed files

The NGINX access, common context, header filter and module registration files. The source map and paired origin documents record the upstream revisions.

## Commands executed

C17 compilation with NGINX 1.31.8 headers and the installed libModSecurity SDK passed. A C fixture compiled the production precontent and HTTP 204 functions and verified request ownership, asynchronous re-entry, terminal status propagation and protocol-specific header projection.

## Security impact

The fallback preserves inspection when the NGINX access phase completes ahead of the connector and keeps the response handling within the native lifecycle. Rule results and technical failures follow the existing request-result mapping.

## Runtime evidence

The C fixture exercises lifecycle transitions. A native host run is separate evidence.

## Known limitations

Two opt-in Framework fixtures fail to compile against both the base and candidate because their extracted functions lack `ngx_http_modsecurity_access_result` or `ngx_http_modsecurity_capture_error_page`.

## Remaining risks

Further upstream header-list changes need a corresponding review of Parent header accounting and sanity checks.

## Checks not run and rationale

The complete NGINX lifecycle matrix requires a prepared pinned runtime. Local compilation and fixtures cover this change before exact-head CI.

## Final diff and review status

The patch records the selected upstream changes and the local validation limits.
