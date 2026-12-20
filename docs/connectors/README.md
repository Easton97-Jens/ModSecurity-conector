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

## Build and evidence

The root `Makefile` delegates reusable tests to the independently versioned
Framework. `make build-<host>` establishes only its selected build result.
`make check-config-<host>` and host runtime targets have separate prerequisites
and evidence. A blocked or unexecuted host test is not a pass.

Configuration references are generated from the source and renderer contracts.
Update those sources before regenerating the English and German references.
Historical reports may describe removed external routes; their dated results
are not current connector selections.
