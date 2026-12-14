# Bind native Envoy ext_proc events to an operator-selected run

**Language:** English | [Deutsch](CR-20261212-envoy-native-event-provenance.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-envoy-native-event-provenance |
| Date (UTC) | 2026-12-12 |
| Base revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation and problem statement

Audit acceptance needs to correlate the native Common event and the ModSecurity audit record for an ext_proc exchange. Without a trusted run identifier, that relationship cannot be proved.

## Acceptance criteria

- Supply a service-owned run identifier to Common without allowing a request to choose it.
- Reject malformed or oversized identifiers at startup.
- Preserve the default service behavior when the optional identifier is absent.
- Verify native build, startup validation, host event binding, and cleanup.

## Implementation decision and rationale

The processor reads `MSCONNECTOR_ENVOY_NATIVE_RUN_ID` once at service startup, validates its alphabet and length, and stores the value in its runtime instance. The value comes from the operator's process environment, not request headers or body data.

## Changed files

The Envoy ext_proc processor, Common runtime engine integration, their focused tests, and this EN/DE Change Record.

## Commands executed

The Envoy native service was built against pinned libmodsecurity. A valid identifier and the default configuration passed startup checks; an invalid identifier was rejected. TLS HTTP/1.1 host probes inspected Common events, ModSecurity audit entries, and service cleanup. The candidate `make full-lifecycle-envoy-ext-proc` run ended with Make exit 2 because 13 selected cases remain unexecuted.

## Security impact

The identifier is controlled by the service operator and validated before the service accepts traffic. HTTP clients cannot supply or override it.

## Runtime evidence

The focused Envoy host probes and the `envoy80-json-budget-20261212` candidate run record native event provenance. The candidate run's artifact validation passed; its strict 80-case completion check failed because 13 cases remain unexecuted.

## Known limitations

The complete 80-case Envoy acceptance and final Parent/Framework pin are still open. Focused host probes and the candidate run do not establish final integrated acceptance.

## Remaining risks

The 13 unexecuted cases and the exact integrated candidate still require their own native and CI evidence.

## Checks not run and rationale

The final integrated full lifecycle run cannot be claimed until the Framework candidate contains all required case paths and is pinned by the official workflow.

## Final diff and review status

This Change Record describes the scoped Parent product change. Its PR and the companion Framework PR remain under review and are not yet integrated.
