# Change Record: CR-20261129-envoy-overlay-cleanup-error

**Language:** English | [Deutsch](CR-20261129-envoy-overlay-cleanup-error.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-envoy-overlay-cleanup-error |
| Date (UTC) | 2026-11-29 |
| Base revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation and problem statement

The Framework Go overlay references `processor.ErrCommonRuntimeTransactionCleanupTimeout` in untagged tests. Before the change the default build stopped in `internal/composite` and `internal/compositetraefik` with an undefined symbol. The sentinel was declared only in the CGo source selected by `libmodsecurity`.

## Acceptance criteria

Both build variants discover and pass the Envoy Go overlay tests. The tagged run exercises the real Common runtime with the pinned ModSecurity 3.0.17 SDK.

## Implementation decision and rationale

Declare the existing cleanup timeout sentinel next to the processor transaction contract. Both variants use the same error identity and message. The sentinel for native shutdown stays in the native engine source.

## Changed files

- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`
- `connectors/envoy/ext_proc/internal/processor/processor.go`
- This Change Record and its German companion

## Commands executed

- `rtk bypass python -P -B connector_native_tests/go_invoke.py` with `ON_DEMAND_TESTS=1` and `GOFLAGS=-json`. The baseline exited 1 with 305 passing leaf tests and two packages that failed to compile. The patched default run exited 0 with 391 passing leaf tests.
- The same invoker with `GOFLAGS=-json -tags=libmodsecurity`, `CGO_ENABLED=1`, the Common archive and verified ModSecurity 3.0.17 SDK exited 0 with 437 passing leaf tests.
- `rtk bypass gofmt -l` for both Go files produced empty output. `rtk bypass git diff --check` succeeded for the Go change.

## Security impact

The change preserves the cleanup timeout identity and controlled restart signal. Both companion packages can verify this signal in the default build.

## Runtime evidence

The tagged suite exercised the four-phase Common runtime and the cleanup fault after opening a real native transaction. The separate Envoy host runs exercised the clean Parent base and Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`.

## Known limitations

Runtime results for the clean base and test results for the working change have separate revision evidence.

## Remaining risks

Full connector acceptance depends on the separate lifecycle and protocol evidence for each Envoy route.

## Checks not run and rationale

Full repository CI and hosted analysis were outside this local test run.

## Final diff and review status

The Go changes were reviewed locally in an isolated checkout. Delivery and remote review are pending.
