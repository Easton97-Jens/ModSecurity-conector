# Common behavior of all connectors

**Language:** English | [Deutsch](connector-behavior-target.de.md)

Every connector should answer the same request in the same way. This page is the
target for that work. It does not describe what a connector does today: the
[status in the README](../README.md#status-comparison) shows the measured
differences, and recorded evidence is listed in the
[readiness report](../reports/current/readiness.md).

## Scope

The target applies to these profiles:

`apache`, `nginx`, `haproxy-htx`, `envoy-ext-proc`, `traefik-native-uds`,
`lighttpd-patched`, `lighttpd-stock`

Envoy meets the target with `envoy-ext-proc` and Traefik with `traefik-native-uds`.
`envoy-ext-authz` and `traefik-forwardauth` are limited variants. They block in
phases 1 to 3, but cannot abort a late response. Therefore they have no `strict`
mode, cannot enforce a late match in `off`, and do not change the status of a
response in Phase 4. Use the full variants where all connectors must behave the
same.

`haproxy-spoe-spop` is being removed.

## Rules and responses

"Backend" states whether the request may reach the application.

| Situation | `off` | `safe` | `strict` | Backend |
| --- | --- | --- | --- | --- |
| No rule matches | Complete original response | Complete original response | Complete original response | Yes |
| Phase 1 or 2 denies | Status of the rule | Status of the rule | Status of the rule | No |
| Phase 1 redirects | Status and target of the rule | Status and target of the rule | Status and target of the rule | No |
| Phase 3 denies or redirects | Status and target of the rule | Status and target of the rule | Status and target of the rule | Yes |
| Phase 4 denies, response up to 64 KiB | Status of the rule | Status of the rule | Status of the rule | Yes |
| Phase 4 denies, longer response | Connection ends early, and the client can tell | Complete response, match is logged | Connection ends early, and the client can tell | Yes |
| The application aborts a response up to 64 KiB | `5xx` | `5xx` | `5xx` | Yes |

The limit of 64 KiB includes a response of exactly 65,536 bytes. It applies to
responses with `Content-Length` and to chunked responses. A request body that
is sent without a length is handled like one with `Content-Length`. `HEAD`
returns the status of the application.

If a host has not sent any part of a longer response yet, `off` and `strict` may also
answer with the status of the rule.

`off` does not switch inspection off. It adds no softer handling to the decision of
the engine, so a late match ends the response as in `strict`. This matches the
[Phase 4 results](https://github.com/Easton97-Jens/ModSecurity-conector/blob/e35695d/docs/phase4-response-result.md)
that `master` already documents for Apache, NGINX, HAProxy, and lighttpd.

## Phase 4 log

Each connector can log its Phase 4 matches and decisions. Every match gives an entry with
the rule ID, in all three modes and also when the response was already delivered. In a
separate log, an entry is one JSON line.

The operator chooses the destination for each connector:

| Destination | Result |
| --- | --- |
| Separate log | The connector writes the lines to its own file |
| General log | The matches appear in the normal log of the host |
| Off (default) | No Phase 4 log |

The choice changes only the log. The connector decides the same way with every
destination.

## Limits that every profile must reach

| Property | Target |
| --- | --- |
| Request body | 1 MiB passes. A lower host default has to be raised in the example. |
| Request headers | 90 additional headers pass |
| Simultaneous requests | 120 requests of one second each all succeed |

These are minimum values. A host may allow more. The status for a request above
a limit is not unified yet: today it is `413`, `500` or `503`, depending on the host.

## Protocols

| Protocol | Target | Exception |
| --- | --- | --- |
| HTTP/1.1 | All profiles | None |
| HTTP/2 | All profiles | None |
| HTTP/3 | NGINX, HAProxy, Envoy, Traefik | Apache httpd and lighttpd |

Neither Apache httpd nor lighttpd has HTTP/3 in a release (as of 25 December
2026). For Apache there is an
[external module that its developers call experimental](https://codeit.guru/apache-http3-pr-699-mpm-quic-backport-2-4-68/).
The lighttpd developers describe HTTP/3 as
[planned but not ready](https://redmine.lighttpd.net/boards/3/topics/9787).
A connector cannot add a protocol that its host lacks. Where clients need
HTTP/3 with these hosts, a proxy with HTTP/3 has to run in front of them.

## Check a connector

The Framework contains the target in machine-readable form and compares a
running host with it. Start the host with the Framework rules
`tests/rules/no-crs-baseline.conf` and a loopback port as its upstream, then run
this command in the Framework:

```sh
make check-connector-parity PARITY_PROFILE=nginx PARITY_MODE=strict \
  PARITY_URL=http://127.0.0.1:8080 PARITY_BACKEND_PORT=8081
```

The result is a developer check. It is not canonical runtime evidence.
