# Change Record: CR-20261129-b5-response-companion

**Language:** English | [Deutsch](CR-20261129-b5-response-companion.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-b5-response-companion |
| Date (UTC) | 2026-11-29 |
| Base revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation and problem statement

Envoy `ext_authz` and Traefik `forwardAuth` counted open handoffs and claimed responses against the same 64-place budget. Long-lived responses consumed both this budget and private MRC1 worker capacity.

## Acceptance criteria

A successful `CLAIM` releases pending capacity immediately. The Runtime admits up to 64 pending handoffs and 128 live companions in total. The Runtime-backed listener admits 144 workers and the generic backend listener admits 64. Existing correlation and fail-closed behavior remain effective.

## Implementation decision and rationale

Handoff reserves a live entry before authorization succeeds. The lock serializes counting pending reservations and transferring each reservation to its session. The stable pool preserves lease addresses. Each entry stores the immutable canonical ID for duplicate checks, while the transaction stores the full phase contract. This avoids duplicating large contract data in the enlarged pool.

## Changed files

- `common/runtime/msconnector_runtime.c`
- `common/runtime/msconnector_runtime.h`
- `common/runtime/response_companion_transport.c`
- `common/runtime/response_companion_transport.h`
- `common/docs/transaction-phase-contract.md`
- `common/docs/transaction-phase-contract.de.md`
- `reports/audits/change-records/CR-20261129-b5-response-companion.md`
- `reports/audits/change-records/CR-20261129-b5-response-companion.de.md`

## Commands executed

- Strict C17 compilation against libModSecurity `v3.0.17` and the supplemental candidate admission and cleanup test passed.
- `EngineResponseLimits.test_native_response_transport_precommit_release_and_reuse` passed against Framework `987cd75434a7fd46d18b5140cc35e45ec36a57c7` and libModSecurity `v3.0.17`.
- `EngineResponseLimits.test_native_transaction_companion_serialization_and_phase_contracts` reached an unrelated Strict profile assertion in the pinned fixture. The isolated assertion failed identically at the base revision and on the candidate. The preceding capacity, reclaim and cleanup assertions ran successfully.
- `NativeLifecycleObserverTests.test_actual_companion_typed_joins_eos_and_failed_ownership_controls` passed.
- The transport syntax check with `-Wall -Wextra -Werror` and `git diff --check` passed.
- `make check-bilingual-docs check-doc-links` and `ci/tools/new-change-record.py check` passed.

## Security impact

A replay cannot take or reclaim a claimed entry. Pending expiry leaves active leases to their session owner. Shutdown closes admission and lets existing owners release or cancel. Authorization fails closed when the live or pending budget is exhausted. The private protocol and peer checks remain the same.

## Runtime evidence

Local tests ran real Common Runtime and libModSecurity. The MRC1 test exercised the local Unix-socket transport. The supplemental check verified 65 concurrent claimed sessions, both admission limits, reuse, single claim and shutdown cleanup.

## Known limitations

The limits apply per service process. The shared live budget can still saturate under sustained load.

## Remaining risks

The change extends the bounded capacity and separates pending admission from streaming. Traffic classes sharing one process still compete for the live budget.

## Checks not run and rationale

Local Sonar was suspended by the operator. Host traffic and protocol matrices were outside this scoped change.

## Final diff and review status

The scoped Parent diff received independent ownership and resource review. Removing the unused full-contract copy addressed the stack-size regression found during review and the first native test run. Local validation covers the modified Runtime and transport.
