# Change Record: CR-20261225-ext-proc-failed-transaction

**Language:** English | [Deutsch](CR-20261225-ext-proc-failed-transaction.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-ext-proc-failed-transaction |
| Date (UTC) | 2026-12-25 |
| Base revision | `3e759b1a4bb7be65e909bc6fa3ca19b7a1bcce0b` |

## Motivation and problem statement

The `envoy-ext-proc` service stopped when a response exceeded `SecResponseBodyLimit` with the action `Reject`. The engine reports such a response as a processing failure. When the transaction closed, the service treated every stored failure as an unsafe cleanup and ended itself. Envoy then answered every request with `500` until the service was restarted. All three Phase 4 modes were affected.

## Acceptance criteria

- A response above the limit ends only its own transaction.
- The service keeps serving other requests.
- The failure is still reported and its terminal event is still written.
- The service still stops when an event cannot be written or a transaction cannot be freed safely.

## Implementation decision and rationale

- The new error `ErrTransactionFailed` marks a transaction that failed while it was processed. The service uses it only when the terminal event was written and the native resources were freed.
- `IsTransactionLocalFailure` decides in one place which cleanup failures concern a single transaction. The stream handler and the composite coordinator both use it.
- A transaction that already failed keeps its first cause when it closes.
- Ignoring all cleanup failures was considered. It would also hide lost events and leaked native resources.

## Changed files

- `connectors/envoy/ext_proc/internal/processor/processor.go`
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`
- `connectors/envoy/ext_proc/internal/composite/coordinator.go`
- `connectors/envoy/README.md` and `README.de.md`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only.

| Command | Result |
| --- | --- |
| Envoy 1.40.2 with libModSecurity 3.0.19: 12 responses of 3 MB in each of the modes Safe, Strict, and Off, each followed by a normal request | The service answered all 36 following requests with 200. The base revision stopped after one to three such responses |
| `go test` for all packages of the module with the tag `libmodsecurity` | exit 0 |
| New regression test: two transactions above the limit, then a normal one | exit 0 |
| `go vet` | no message |

## Security impact

The change improves the availability of the service. Decisions, limits, and the fail-closed behavior of Envoy do not change. A response above the limit is still not delivered completely.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- The client sees a response above the limit as an aborted transfer after status 200, because Envoy has already sent the headers.
- The regression test belongs to the Framework and follows there, because it uses the new error.

## Remaining risks

None beyond the limitations above.

## Checks not run and rationale

- Framework host campaigns for Envoy: they run on demand.
- Local Sonar secrets scan: `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
