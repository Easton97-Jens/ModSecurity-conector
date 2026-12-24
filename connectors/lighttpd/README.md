# lighttpd native connector

**Language:** English | [Deutsch](README.de.md)

The retained integration builds the C module
[`module/mod_msconnector.c`](module/mod_msconnector.c) with the matched
patched lighttpd core. The patch supplies borrowed request and HTTP/1.1
identity response entity hooks. The module maps these host inputs to
libModSecurity through [`src/lighttpd_modsecurity_mapper.c`](src/lighttpd_modsecurity_mapper.c)
and Common Runtime.

Use `make -C connectors/lighttpd build-lighttpd-patched-host` with an
external `BUILD_ROOT` and the selected lighttpd/libModSecurity build inputs.
`check-lighttpd-patched-host` checks the staged binary, matching module,
and configuration load. A build or config check is not P1–P4 runtime
qualification. The native runtime smoke is a separately gated host test;
consult the [lighttpd guide](../../docs/connectors/lighttpd.md) and
[capability declaration](capabilities.json) before relying on behavior.

The module is repository-owned. Host provenance is in
[ORIGIN](ORIGIN.md) and [the version contract](lighttpd-version.contract).

## Phase-4 result by response type

A rule such as `phase:4,deny,status:403` can only change the status while no
part of the response has been forwarded. The connectors differ in how long
they can wait, so the same rule can have a different visible result on each
host. Compare the same section in the [Apache](../apache/README.md#phase-4-result-by-response-type),
[NGINX](../nginx/README.md#phase-4-result-by-response-type) and
[HAProxy](../haproxy/README.md#phase-4-result-by-response-type) README.

The table covers HTTP/1.1 responses from a backend through `mod_proxy`. The
result depends on `server.stream-response-body`.

| `server.stream-response-body` | `off` and `safe` | `strict` |
| --- | --- | --- |
| `0` (lighttpd default) | `403` | `403` |
| `1`, end of response reached before the headers were sent | `403` | `403` |
| `1`, headers already sent | Complete response with its original status; the match is logged | The connection is closed and the response is incomplete |

With `1`, a small response can end up in either of the last two rows. Set `0`
when a Phase-4 match has to produce a `403`.

## Redirect rules

A rule with `redirect:` does not redirect on lighttpd. The module answers with
`403` and sends no `Location` header; the request is still blocked. See the
`redirect` entry in the [capability declaration](capabilities.json).
