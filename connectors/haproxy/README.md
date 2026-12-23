# HAProxy native connector

**Language:** English | [Deutsch](README.de.md)

The retained HAProxy connector is the C HTX filter in
[`htx-overlay/`](htx-overlay/). The overlay copies the filter, its
[`src/`](src/) binding and mapper, Common sources, and the Makefile patch
into a version-checked HAProxy source tree. It produces a HAProxy binary
with the filter compiled in; it does not produce a standalone service.

The host source and libModSecurity headers/library must be selected by the
documented build inputs. The build entry point is
`make -C connectors/haproxy build-htx-overlay`, with `BUILD_ROOT` outside
the checkout and `HAPROXY_HTX_SOURCE_DIR` pointing to the verified source.
`build-modsecurity-binding` checks and builds the C binding first.
`check-htx-overlay` checks the overlay contract without claiming traffic
behavior. Native host smoke and capability claims require current run
artifacts; see the [HAProxy guide](../../docs/connectors/haproxy.md) and
[capability declaration](capabilities.json).

No upstream HAProxy source is vendored here. Origin and version details are
in [ORIGIN](ORIGIN.md) and
[`htx-overlay/version-contract.json`](htx-overlay/version-contract.json).

## Phase-4 result by response type

A rule such as `phase:4,deny,status:403` can only change the status while no
part of the response has been forwarded. The connectors differ in how long
they can wait, so the same rule can have a different visible result on each
host. Compare the same section in the [Apache](../apache/README.md#phase-4-result-by-response-type),
[NGINX](../nginx/README.md#phase-4-result-by-response-type) and
[lighttpd](../lighttpd/README.md#phase-4-result-by-response-type) README.

The HTX filter forwards response data while it inspects it. A Phase-4 match
therefore never produces a `403` here, not even for a small response.

| `phase4-mode` | Result of a Phase-4 match |
| --- | --- |
| `off` and `safe` | Complete response with its original status; the match is logged |
| `strict` | The connection is closed; the client receives no response or an incomplete one |

Use `strict` when a match must stop the response. Use Phase 3 when the
decision can be made from the response headers; Phase 3 can still answer with
`403`.
