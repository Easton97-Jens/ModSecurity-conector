# HAProxy HTX connector

**Language:** English | [Deutsch](README.de.md)

The sole active HAProxy profile is `haproxy-htx` (ID3). The SPOP/SPOA
agent, request service, transport-specific sources and examples are removed.
ID4 remains reserved; removed names do not select HTX through an alias.

The active host embeds the [Rust HTX DirectEngine/native SDK WAF](../../modsecurity-connectors/haproxy/README.md).
The default native builder selects `native-htx,native-engine`; `--direct-engine`
is retained as an explicit compatibility option. A response observer without
its native engine is not an active WAF build.

## Build and run entrypoints

Use the existing external `BUILD_ROOT`, selected native SDK headers/library,
Rust toolchain and Cargo home described by the Rust connector guide. The
HAProxy source and archive must match `htx-overlay/version-contract.json`.
The output path must be fresh, external and below `BUILD_ROOT`.

```sh
make -C connectors/haproxy build-htx-overlay \
  PYTHON="$PYTHON" \
  HAPROXY_HTX_SOURCE_DIR="$HAPROXY_SOURCE" \
  HAPROXY_HTX_ARCHIVE="$HAPROXY_ARCHIVE" \
  HAPROXY_HTX_BUILD_DIR="$BUILD_ROOT/haproxy-rust-htx"
```

`build-starter` selects the same Rust/native HTX build. `self-test` selects
`test-htx-overlay`; neither name starts a retired agent. A completed native
build writes `build-review.json`. A real host run is a separate, explicit action:

```sh
ON_DEMAND_TESTS=1 make -C connectors/haproxy runtime-smoke-haproxy-htx \
  PYTHON="$PYTHON" \
  HAPROXY_HTX_BUILD_REVIEW="$HAPROXY_HTX_BUILD_REVIEW" \
  HAPROXY_HTX_BUILD_REVIEW_SHA256="$HAPROXY_HTX_BUILD_REVIEW_SHA256" \
  MODSECURITY_VERSION="$MODSECURITY_VERSION" \
  CONNECTOR_TEST_OUTPUT_ROOT="$CONNECTOR_TEST_OUTPUT_ROOT"
```

This consumes the exact existing `connector_native_tests.haproxy_direct_native`
CLI and its build-review/SDK/source/cleanup guards. Explicit checkout/revision,
Framework and external-output contracts still apply. The wrapper does not
rebuild the host or substitute the retired transport.

## Preserved contracts and references

libModSecurity exclusively owns request/response inspection limits and actions:
`SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`,
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. The connector adds no
inspection-prefix truncation or policy fallback. Checked counters, borrowed
chunks, EOS, native ownership, mapping and cleanup remain unchanged.

The shared C binding/mapper and C HTX overlay remain reference sources.
`build-modsecurity-binding`, `self-test-modsecurity-binding` and
`self-test-modsecurity-binding-crs` are explicit reference entrypoints; they are
separate from the default Rust WAF build. Generic MRC1 contracts remain available
to their shared consumers and do not resurrect SPOP.

Source wiring, mocks, metadata and builds prove their own layer. This retirement
supplies no new native host run, H2/H3, reload/load, Strict abort or full-profile
acceptance. Direct HTX Off/Safe support and its existing evidence retain their
original source identities. Historical SPOP records are preserved as history in
[SOURCE_MAP.json](SOURCE_MAP.json), [ORIGIN.md](ORIGIN.md) and existing reports;
none becomes an HTX result.
