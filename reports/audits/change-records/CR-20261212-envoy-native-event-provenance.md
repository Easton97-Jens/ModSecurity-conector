# Bind native Envoy ext_proc events to an operator-selected run

**Language** | [Deutsch](CR-20261212-envoy-native-event-provenance.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-envoy-native-event-provenance |
| UTC date | 2026-12-12 |
| Parent base revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation and decision

Audit acceptance needs to correlate the native Common event and the ModSecurity audit record for an ext_proc exchange. The processor reads the optional `MSCONNECTOR_ENVOY_NATIVE_RUN_ID` at service startup and supplies the trusted identifier to Common. It validates the alphabet and length and stores the value in the runtime instance. HTTP requests never choose this identifier.

## Validation

The native service built against pinned libmodsecurity. A valid identifier and the default configuration passed startup checks. An invalid identifier triggered the native configuration failure. Real TLS HTTP/1.1 probes reopened raw Common events, ModSecurity audit entries and process cleanup. The focused Framework checks and final integrated acceptance run are delivered independently.
