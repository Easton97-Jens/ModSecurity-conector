# Traefik source

**Language:** English | [Deutsch](README.de.md)

- `traefik_build_starter.c` provides compile-time metadata.
- `traefik_decision_service.h` / `.c` implement the local decision-service
  starter; `traefik_decision_service_main.c` provides `--decide-uri`.
- `traefik_modsecurity_mapper.c` adapts the Common request/response contracts.
- `traefik_forwardauth_service_main.c` selects the compatibility `forwardAuth`
  profile and the shared HTTP authorization runtime.
- `traefik_engine_service.c` implements the separate private-UDS native engine
  service with `--check-config --config PATH` and
  `--serve --config PATH --socket PATH` commands.

Product binaries no longer accept `--self-test`. Decision, engine protocol and
listener-ownership regression definitions now live in the pinned Framework
under `connector_native_tests/connectors/traefik/src/`. Fault-injection hook
state is Framework-owned; production compilation uses neutral operation seams.

From the Connector root run
`make -C connectors/traefik self-test-decision-service ON_DEMAND_TESTS=1` or
`make -C connectors/traefik test-engine-service ON_DEMAND_TESTS=1`.
The engine test additionally requires an explicit short external
`TRAEFIK_ENGINE_SOCKET_TEST_PARENT`; the Framework allocates a private child.
Native middleware tests run through `framework-go-test` with a read-only Go
overlay, preserving package-private assertions without adding tests to product
packages. Default Go selection remains inventory-limited; the full specialist
module is selected only with explicit `ON_DEMAND_TESTS=1`.

Harnesses, fixtures and runtime smoke scripts belong to Framework
`connector_suite/adapters/traefik/`. Product services and builds remain in the
Connector and do not load Framework code. Native middleware and compatibility
`forwardAuth` remain separate evidence profiles. A build or local test does not
promote hosted request/response support.

## Operator run identity

`--serve` accepts optional `--run-id TOKEN`. The token contains 1–128 ASCII
characters from `[A-Za-z0-9._:-]`; empty, invalid, overlong or repeated values
are usage errors. `--check-config` does not accept `--run-id`. Omission retains
the previous event behavior. The value comes only from the operator command,
is copied into service-owned storage before traffic, and is copied into each
transaction before native P1. Request headers and BEGIN payload fields cannot
supply or override it.

When an `event_path` is configured, genuine phase-completion and completed
native/contract cleanup events carry this `run_id`. It identifies the run only:
`transport_case_id` and `connection_id` remain absent. A client/host probe must
independently establish physical connection, stream and case correlation. This
option does not change rule decisions or establish a Traefik host PASS.
