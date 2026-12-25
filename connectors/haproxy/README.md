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

A response of up to 64 KiB waits until Phase 4 is decided. The client then
receives the status or the redirect of the rule, in every mode. A larger
response is forwarded while it is inspected; a late match gets the result of
the selected mode. All four connectors follow this rule. The table, the
exceptions, and the error statuses are in
[What the client sees when a Phase-4 rule matches](../../docs/phase4-response-result.md).

On HAProxy:

- Set `tune.bufsize` to at least `81920`. The held response waits in this
  buffer together with its headers. HAProxy prints a warning at startup when
  the value is smaller, and then releases every response that does not fit.
- To keep a request away from the backend until Phase 2 is decided, set
  `option http-buffer-request` in the proxy and `request-body-mode buffered` on
  the filter. The example configurations do this. A body that does not fit into
  the buffer then gets `413`. Without these settings the body is forwarded
  while it is inspected, and a P2 match can arrive after the backend has
  received the request.
- Declare `filter modsecurity-htx` in the frontend and before
  `filter compression`. Filters run in this order, and behind the compression
  filter the rules would only see compressed bytes. HAProxy refuses to start
  when the order is wrong within one proxy.
- `haproxy -c` also loads the rules file and names the file and line of an
  error.
- HTTP/2 needs no extra build option. For HTTP/3 build the overlay with
  `HAPROXY_HTX_QUIC=1`; this needs the QUIC API of OpenSSL 3.5 or newer.
