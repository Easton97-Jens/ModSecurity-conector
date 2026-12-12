# HAProxy source

**Language:** English | [Deutsch](README.de.md)

`haproxy_spoa_agent_starter.h` / `.c` retain the local starter decision API;
`haproxy_spoa_main.c` provides `--describe`. `haproxy_spop_diagnostic_runtime.c`
implements the SPOP service and its production/legacy serving commands.
`haproxy_modsecurity_binding.h` / `.c` own libmodsecurity transaction, body,
intervention and error handling. `haproxy_modsecurity_mapper.h` / `.c` adapt the
host metadata. Productive legacy evaluation helpers remain in the binding
because the legacy SPOP server calls them.

The product build `make -C connectors/haproxy build-modsecurity-binding` creates
`libhaproxy-modsecurity-binding.a`. It no longer builds a test executable or
links the Common test-result model. SDK compatibility compile/link probes stay
in the product build, including the optional logged-ID-list availability probe.
That list does not identify the causally disruptive rule; neither its first
nor its last entry is authoritative. Disruptive rule correlation uses only
validated metadata from the actual intervention record. Missing or ambiguous
metadata cannot turn a block into Allow; required baseline API checks remain
unchanged.

A bounded snapshot before and after P4 observes new native logged rule IDs.
Complete observations end with `phase_complete`, including zero matches;
missing or inconsistent optional API data yields `observation_incomplete`.
The SPOP owner writes these observations at successful Allow-EOS before RELEASE.
Without OUTCOME, host action and client transport remain unobserved; a later
validated OUTCOME has its own `host_outcome` row.

Parent P4 snapshot and EOS regression seams in `connectors/haproxy/tests` run
through `make test-common-unit` with explicit native dependency paths and an
external `OUTPUT_ROOT`. Both optional API variants and the runner's plain and
sanitizer modes are covered. Controlled native EOS/RELEASE seams establish
component behavior, not full host execution or H2 stream isolation.

Embedded starter, binding and SPOP regression definitions now belong to the
pinned Framework under `connector_native_tests/connectors/haproxy/src/`.
The standalone binding driver lives at
`connector_suite/adapters/haproxy/src/haproxy_modsecurity_binding_self_test.c`.
Product binaries no longer provide `--self-test` or `--runtime-self-test`.

From the Connector root run one named specialist target with explicit
`ON_DEMAND_TESTS=1`: `self-test-spoa`, `self-test-spoa-runtime`,
`self-test-modsecurity-binding`, or `self-test-modsecurity-binding-crs` through
`make -C connectors/haproxy`. The CRS target additionally requires
`MODSECURITY_RULE_PREAMBLE_FILE` naming an existing preamble. The Framework
requires the explicit checkout/revision and external outputs, preserves all
assertions, and does not activate these specialist suites by default.

Other harnesses and fixtures belong to Framework
`connector_suite/adapters/haproxy/`. Native HTX and SPOE/SPOP with a response
companion remain distinct runtime profiles. Source, compilation and local
self-tests alone do not establish hosted lifecycle or response-body evidence.

## SPOP runtime modules

The SPOP runtime compiles as separate modules. `haproxy_spop_diagnostic_runtime.c`
holds the command line and `main`. Twelve modules hold the rest. All of them
include the private header `haproxy_spop_runtime_internal.h`, which declares
the macros, types, functions and state that the modules share. Everything else
in a module stays `static`. Product code outside the runtime must not include
the private headers or a module; only tests use the private interface.

The Makefile variable `SPOP_RUNTIME_SOURCES` lists the main file first and
then each module once. The Framework reads this list, so add a new module
there.

| File | Content |
| --- | --- |
| `haproxy_spop_runtime_internal.h` | Private interface: shared macros, types, function prototypes and state |
| `haproxy_spop_runtime_types.h` | SPOP wire constants, runtime limits and shared state types |
| `haproxy_spop_runtime_support.c` | Signals, serialized log lines, private files and deadline socket I/O |
| `haproxy_spop_runtime_wire.c` | SPOP varint and typed-data encoding and decoding primitives |
| `haproxy_spop_runtime_notify.c` | NOTIFY request model and message argument parsers |
| `haproxy_spop_runtime_frames.c` | ACK set-var payloads, HELLO negotiation and frame send/receive |
| `haproxy_spop_runtime_config.c` | Agent configuration defaults, keys and file loading |
| `haproxy_spop_runtime_decision_log.c` | JSON decision log and Phase 4 Common event records |
| `haproxy_spop_runtime_transactions.c` | Peer limits, transaction cache and NOTIFY failure outcomes |
| `haproxy_spop_runtime_production.c` | Production NOTIFY processing and owner task admission |
| `haproxy_spop_runtime_owner_queue.c` | Native owner thread and its bounded task queue |
| `haproxy_spop_runtime_native_bridge.c` | Bridge from owner tasks to the native ModSecurity decision |
| `haproxy_spop_runtime_connections.c` | Legacy evaluation, NOTIFY dispatch, connection workers and accept loop |
| `haproxy_spop_runtime_agent.c` | Agent logs, engine start-up and bounded runtime teardown |
