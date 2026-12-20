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
