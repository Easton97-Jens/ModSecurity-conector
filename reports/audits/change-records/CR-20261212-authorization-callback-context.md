# Isolate authorization callback diagnostics

**Language:** English | [Deutsch](CR-20261212-authorization-callback-context.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-authorization-callback-context |
| Date (UTC) | 2026-12-12 |
| Base revision | `ed597c8951ef8b2c5ee2be06ebd717758f664720` |

## Motivation and problem statement

Five Native target Sonar jobs reported C-Security S5145 on the Common authorization completion and companion handoff call sites. Three project findings per target resolved the indirect calls to a logging sink. The installed Envoy and Traefik callbacks use the transaction to transfer ownership or complete the private reply attestation. Their diagnostics may be unset on failure and were sharing the request-processing error buffer.

## Implementation decision and rationale

Each callback receives a typed invocation object. The service initializes a dedicated diagnostic before the callback. Failures still use the fixed code and source labels. The callback lock, success conventions, ownership transfer, and protected reservation remain in place. The invocation and diagnostic buffers are valid for the duration of the call.

## Acceptance criteria

- Preserve response codes, ownership transfer and cleanup for successful and failed callbacks.
- Preserve the existing one-line classified diagnostic and the bounded runtime test.
- Compile the Envoy and Traefik producers and read the complete native Target Matrix on the proposed revision.

## Changed files

The Common authorization service and callback header, both adapter registrations, and the Common authorization regression.

## Commands executed

The Common plain and ASan/UBSan tests passed. Envoy ext_authz, ext_proc and composite and the Traefik forwardAuth service built with the pinned SDK.

## Security impact

Runtime callback diagnostics are initialized independently of earlier request-processing diagnostics. Log output continues to capture only fixed classification labels.

## Runtime evidence

The Common runtime regression covers the authorization completion callback and its bounded classification output.

## Known limitations

The local builds and tests establish runtime interface compatibility. The five successful Sonar analyses require exact-head CI evidence.

## Remaining risks

The exact native analysis must verify the indirect-call model for the typed callbacks.

## Checks not run and rationale

A complete hosted native Sonar run is pending the tested PR revision.

## Final diff and review status

The listed common and connector changes were reviewed against the current Parent and Framework pin.
