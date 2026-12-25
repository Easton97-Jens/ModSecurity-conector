# Change Record: CR-20261225-connector-parity

**Language:** English | [Deutsch](CR-20261225-connector-parity.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-connector-parity |
| Date (UTC) | 2026-12-25 |
| Base revision | `0a2b9afb9a8a8fe029de86655a61f04fdc8dec7d` |

## Motivation and problem statement

The four connectors answered the same rule match differently. A Phase 4 denial returned `403` on one host, a cut-off response on another, and the original response on a third. HTTP/2 worked only in part, HTTP/3 only on NGINX. Rules also saw a different request on each host: with HTTP/2 on HAProxy, `REQUEST_FILENAME` began with `http://`, so path rules did not match and the OWASP CRS blocked every request.

## Acceptance criteria

- A response of up to 64 KiB gets the status or the redirect of a Phase 4 rule on every host, in every mode and over every supported protocol.
- A larger response gets the result of the selected mode on every host.
- Rules get the same path, server address, and protocol on every host.
- The README states per connector what works and what is missing.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| Common | `response_hold.h` holds the limit of 65536 bytes and the list of media types that are never held. The runtime passes the response protocol as `HTTP/<version>`. |
| Apache | The output filter holds a response of up to 64 KiB. In a larger one it withholds the last bytes until Phase 4 is decided. Rules get the path of an absolute URI and the address that accepted the connection. |
| NGINX | The hold covers proxied, chunked, and error responses in every mode. Slow and HTTP/3 clients get complete responses. A backend that ends its response too early leads to `502`. |
| HAProxy | The HTX filter holds the response in the channel buffer, which needs `tune.bufsize 81920`. It inspects HTTP/3 when built with `HAPROXY_HTX_QUIC=1`. Rules get the path instead of the absolute URI. `haproxy -c` loads the rules. HAProxy refuses `filter compression` in front of the filter, because the rules would then see compressed bytes. |
| lighttpd | The stream hook interface has version 3. It covers HTTP/2, local files, and the hold. The build can include `mod_openssl` with `LIGHTTPD_PATCHED_OPENSSL=1`. The server address no longer comes from the `Host` header. |
| Documentation | The README has a table per connector. New pages describe the Phase 4 result and the protocols. The TODO files list the tested state and describe each open task with its reason, state, steps, files, and completion criterion. |

A hold without a limit would delay large downloads and need much memory. The limit of 64 KiB was already in use for local NGINX responses.

## Changed files

- `common/include/msconnector/`, `common/src/`, `common/runtime/`, `common/docs/`
- `connectors/apache/`, `connectors/nginx/`, `connectors/haproxy/`, `connectors/lighttpd/`
- `README.md`, `docs/`, and their German companions
- `examples/*/configuration-reference.md`, `examples/common/`, and `reports/connector-configuration-inventory.json`, all generated
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Connector builds of Apache 2.4.72, NGINX 1.31.11, HAProxy 3.2.28, and lighttpd 1.4.85 | Pass |
| Live checks over HTTP/1.1 and unencrypted HTTP/2 in `safe`, `strict`, and `off` | Pass in each mode: Apache 237, NGINX 221, HAProxy 171, lighttpd 227 checks |
| The same checks over TLS | Pass with the same numbers |
| The same checks with HTTP/3 in all three modes | Pass in each mode: NGINX 268, HAProxy 216 checks |
| OWASP CRS 4.30.0, 24 checks per host | Pass on all four hosts |
| Reload, restart, and parallel requests | Pass: 8 checks on Apache, NGINX, and HAProxy, 7 on lighttpd |
| Compression in `strict` | Pass on Apache, NGINX, and HAProxy. On lighttpd, 5 checks expect a compressed response that the host sends uncompressed; content and denials are correct |
| Framework test suite, 436 modules, against this change and against `master` | 275 pass and 161 do not pass with either version. No module is worse than before the change |
| `make lint` | Pass |
| `make check-documentation`, change-record check, configuration reference check | Pass |

## Security impact

The change closes ways around the rules:

- Path rules now match HTTP/2 and HTTP/3 requests on HAProxy, and requests with an absolute URI on Apache and HAProxy.
- The client can no longer choose `SERVER_ADDR` on lighttpd with the `Host` header.
- HAProxy cannot be started with a filter order that hides large responses from Phase 4.
- The mode `off` cuts off a late match on every host. HAProxy forwarded it before.

A response of up to 64 KiB per request stays in memory until it is complete.

## Runtime evidence

The host runs were local development checks with libModSecurity 3.0.18. No canonical evidence run was collected or claimed. The capability files therefore use `implemented_not_asserted`.

## Known limitations

- Apache can forward parts of a chunked request body before Phase 2 is decided. A separate change follows.
- Rules do not see the text of a response that the backend has already compressed.
- The hosts still prepare some requests differently. `docs/connectors/README.md` lists the differences.
- The change needs a Framework revision that knows the hold.

## Remaining risks

- HAProxy installations that keep the default `tune.bufsize` get a warning, and a response that does not fit into the buffer is not held.
- The first byte of a small response arrives only when the response is complete. Backends that stream small parts for a long time should use `text/event-stream` or another exempt media type.
- No load test was run.

## Checks not run and rationale

- A canonical evidence run for all four hosts. It needs a clean Parent and Framework revision after the merge.
- Load tests. No load test is part of this repository.
- The opt-in HTTP/2 acceptance run of the Framework for HAProxy. It imports a removed module and cannot start; the live tests cover HTTP/2 instead.

## Final diff and review status

The complete diff was read. Whitespace, links, the EN/DE pairs, and the generated references were checked.
