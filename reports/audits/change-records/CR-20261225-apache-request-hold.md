# Change Record: CR-20261225-apache-request-hold

**Language:** English | [Deutsch](CR-20261225-apache-request-hold.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-apache-request-hold |
| Date (UTC) | 2026-12-25 |
| Base revision | `377ce5c7951287d2e0c9c86137454e22a84d00ce` |

## Motivation and problem statement

ModSecurity decides Phase 2 when the request body is complete. Apache handlers such as `mod_proxy` read the body in parts and forward them at once. A backend could therefore receive parts of a request that Phase 2 denied a moment later. NGINX and lighttpd decide Phase 2 before the backend gets anything.

## Acceptance criteria

- No handler runs and no backend is contacted before Phase 2 is decided.
- An allowed request reaches its handler with an unchanged body, for a known length and for a chunked body, over HTTP/1.1 and HTTP/2.
- Memory use does not grow with the size of the body.
- A body above the limit gets `413`.

## Implementation decision and rationale

- A new handler hook runs before all other handlers. It reads the complete body through the existing filter `MODSECURITY_IN`, which decides Phase 2 at the end of the body.
- The new input filter `MODSECURITY_HOLD` keeps the body and hands it to the handler afterwards. Up to 64 KiB stay in memory. A larger body goes to a temporary file that disappears with the request.
- `LimitRequestBody` applies. Apache does not apply it to proxied requests, whose body it normally does not keep. The hold therefore uses a limit of at least 1 GiB for them. `0` means no limit.
- There is no new directive. `modsecurity off` in a location disables the connector and the hold together.

The earlier plan in `apache-phase-gate-plan.md` proposed a larger change with its own state machine. The hook makes it unnecessary, so the two files were removed.

## Changed files

- `connectors/apache/src/msc_request_hold.c`, `msc_request_hold.h`, and `mod_security3.c`
- `connectors/apache/build/apxs-wrapper.in`, `SOURCE_MAP.json`, and `capabilities.json`
- `README.md`, `connectors/apache/README.md`, `connectors/apache/TODO.md`, `docs/AI-HANDOFF.md`, `docs/connectors/apache.md`, `docs/connectors/request-body-hold-policy.md`, and their German companions
- Removed: `docs/connectors/apache-phase-gate-plan.md` and its German companion
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Apache 2.4.72 connector build | Pass |
| Compiler check of the Apache sources with C17, C23, and C2y | Pass |
| Hold test with its own backend and a probe handler, 126 checks | Pass. The build before this change fails 32 of the 122 checks it can run |
| Live checks over HTTP/1.1 and unencrypted HTTP/2 in `safe`, `strict`, and `off` | Pass, 239 checks in each mode |
| The same checks over TLS in `safe` and `strict` | Pass, 239 checks in each mode |
| OWASP CRS 4.30.0, 24 checks | Pass |
| Reload, restart, and parallel requests, 8 checks | Pass |
| Compression in `strict`, 63 checks | Pass |
| `make check-documentation`, change-record check, configuration reference check | Pass |

## Security impact

The change closes a gap: a denied request body no longer reaches a backend or a script. The temporary file is readable only by the user of the Apache process and is deleted with the request.

An attacker can now make Apache store large bodies on disk. `LimitRequestBody` bounds this, and for proxied requests the limit of 1 GiB applies unless a higher one is set. `SecRequestBodyLimit` with `SecRequestBodyLimitAction Reject` sets a lower limit: the connector stops storing the body as soon as the engine rejects it.

## Runtime evidence

The host runs were local development checks with libModSecurity 3.0.18. No canonical evidence run was collected or claimed. The capability file therefore uses `implemented_not_asserted`.

## Known limitations

- A handler sees the first byte of the body only when the body is complete. A backend that answers while the request is still being sent does not work with an enabled connector.
- The value of `LimitRequestBody` cannot lower the limit for proxied requests below 1 GiB.

## Remaining risks

- Uploads need temporary disk space of the size of the body.
- No load test was run.

## Checks not run and rationale

- A canonical evidence run. It needs a clean Parent and Framework revision after the merge.
- Load tests. No load test is part of this repository.

## Final diff and review status

The complete diff was read. Whitespace, links, and the EN/DE pairs were checked.
