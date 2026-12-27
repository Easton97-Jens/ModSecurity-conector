# HTTP/2 and HTTP/3 support

**Language:** English | [Deutsch](protocol-parity.de.md)

This page shows which client protocols each connector inspects, what the build
needs, and what has not been tested. The behavior of Phase 4 is described in
[What the client sees when a Phase-4 rule matches](phase4-response-result.md).

## Support by connector

| Client protocol | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| HTTP/1.1 | Supported | Supported | Supported | Supported |
| HTTP/2 over TLS (ALPN) | Supported | Supported | Supported | Supported, with a build option |
| HTTP/2 without TLS (h2c, prior knowledge) | Supported | Supported | Supported | Supported |
| HTTP/3 | The host has no HTTP/3 | Supported | Supported | The host has no HTTP/3 |

"Supported" means: Phases 1 to 4, deny, redirect, and the late action were
tested on a running host with this protocol.

## Build requirements

| Host | HTTP/2 | HTTP/3 |
| --- | --- | --- |
| Apache | `mod_http2`; over TLS also `mod_ssl` | Not available |
| NGINX | `--with-http_v2_module`; over TLS also `--with-http_ssl_module` | `--with-http_v3_module` and a TLS library with QUIC support, for example OpenSSL 3.5 or newer |
| HAProxy | Always part of the overlay build, with and without TLS | Build the overlay with `HAPROXY_HTX_QUIC=1`; needs the QUIC API of OpenSSL 3.5 or newer |
| lighttpd | `mod_h2` next to `mod_msconnector`; without it lighttpd turns HTTP/2 off and reports no error. For TLS build with `LIGHTTPD_PATCHED_OPENSSL=1` and load `mod_openssl` | Not available |

## Behavior on multiplexed connections

- Each request has its own ModSecurity transaction. Requests on the same
  connection do not share state.
- A cut-off response resets only its own stream. Other requests on the
  connection continue.
- Rules see the protocol of the client as `HTTP/2.0` or `HTTP/3.0`.

## Not covered

- HTTP/2 or HTTP/3 between the host and the backend
- `Alt-Svc` handling, 0-RTT, connection migration, and WebTransport
- Load tests with many parallel streams

The earlier contents of this page, a dated work log from 2026-08 to 2026-11,
are in the Git history of this file.
