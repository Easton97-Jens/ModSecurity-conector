# Connector documentation

**Language:** English | [Deutsch](README.de.md)

This index covers the four retained C/C++ integrations. Each runs in its host
process as a native module or a filter compiled into a patched host. The
ModSecurity transaction phases are P1 request headers, P2 request body, P3
response headers, and P4 response body. Source, build, and capability metadata
do not by themselves establish runtime behavior.

| Host | Logical profile | Native integration | Guide |
| --- | --- | --- | --- |
| Apache | `apache` | HTTPD module built through APXS | [Apache](apache.md) |
| NGINX | `nginx` | NGINX HTTP module | [NGINX](nginx.md) |
| HAProxy | `haproxy-htx` | HTX filter compiled into a patched HAProxy source tree | [HAProxy](haproxy.md) |
| lighttpd | `lighttpd-patched` | Native module built with the matched patched lighttpd core | [lighttpd](lighttpd.md) |

Use the [build guide](../build/README.md) for prerequisites and the
[body-inspection matrix](../body-inspection-review-matrix.md) for the documented
phase boundaries. The [current readiness report](../../reports/current/readiness.md)
and run-scoped artifacts state what was actually checked at a given revision.

## What rules see

All connectors pass the same view of a request:

- `REQUEST_URI` and `REQUEST_FILENAME` hold the path, also for HTTP/2, HTTP/3,
  and the absolute form `GET http://host/path`.
- `SERVER_ADDR` and `SERVER_PORT` are the address and port that accepted the
  connection. `SERVER_NAME` comes from the `Host` header.
- `REQUEST_PROTOCOL` and `RESPONSE_PROTOCOL` read `HTTP/1.1`, `HTTP/2.0`, or
  `HTTP/3.0`, according to the protocol of the client.

The hosts themselves cause these differences:

| Request | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| Path with `//`, `/./`, or `/../` | Unchanged | Unchanged | Unchanged | Cleaned up before the rules run; the backend gets the same cleaned path |
| Percent-encoded plain characters in the query, such as `%41` | Unchanged | Unchanged | Unchanged | Decoded in `REQUEST_URI_RAW` and `QUERY_STRING` |
| The same header sent twice | One value, joined with a comma | Two values | Two values | One value, joined with a comma |
| `GET http://host` without a path | Path `/` | Path `/` | Path `/` | `400` |
| A fragment (`#`) in the request line | `400` | Accepted | `400` | Accepted, fragment removed |
| `OPTIONS *` | Answered by Apache without rules | `400` | Rules run | Rules run |
| HTTP/1.0 request | `RESPONSE_PROTOCOL` is `HTTP/1.0` | `RESPONSE_PROTOCOL` is `HTTP/1.1` | `HTTP/1.0` | `HTTP/1.0` |

`ARGS` has the same decoded values on every host. A rule on a repeated header
should use an operator such as `@contains` instead of `@streq`.

## Build and evidence

The root `Makefile` delegates reusable tests to the independently versioned
Framework. `make build-<host>` establishes only its selected build result.
`make check-config-<host>` and host runtime targets have separate prerequisites
and evidence. A blocked or unexecuted host test is not a pass.

Configuration references are generated from the source and renderer contracts.
Update those sources before regenerating the English and German references.
Historical reports may describe removed external routes; their dated results
are not current connector selections.
