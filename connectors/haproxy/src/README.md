# HAProxy retained C reference sources

**Language:** English | [Deutsch](README.de.md)

`haproxy_modsecurity_binding.h` / `.c` retain the shared native transaction,
request/response body, intervention, error and cleanup contracts.
`haproxy_modsecurity_mapper.h` / `.c` retain checked host metadata mapping.
The generic and explicit profile entrypoints select or require `haproxy-htx`;
removed SPOP names have no alias. The finite SPOP request-authorization API
and transport-specific agent/backend sources are removed.

HTX body limits remain exclusively owned by libModSecurity. Original owner,
EOS, counters, native error and cleanup handling are preserved. Direct HTX
transactions do not hand off to a response companion. Generic MRC1 contracts
and the retained reference companion checks are separate from the active WAF route.

`make -C connectors/haproxy build-modsecurity-binding` remains an explicit C
reference archive build. `self-test-modsecurity-binding` and
`self-test-modsecurity-binding-crs` delegate to the retained Framework binding
driver with explicit checkout/revision, `ON_DEMAND_TESTS=1` and external output;
the CRS variant also requires `MODSECURITY_RULE_PREAMBLE_FILE`.
The existing SDK API and optional Rule-ID probes remain unchanged. Rule-ID lists
are not authoritative proof of the causally disruptive rule.

The active host build instead uses the [Rust HTX DirectEngine/native SDK WAF](../../../modsecurity-connectors/haproxy/README.md).
See [the connector guide](../README.md) for the real entrypoints and evidence
limits. Source retirement supplies no compile or host-runtime acceptance.
