# Change Record: CR-20261129-b1-parallel-common-runtime

**Language:** English | [Deutsch](CR-20261129-b1-parallel-common-runtime.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-b1-parallel-common-runtime |
| Date (UTC) | 2026-11-29 |
| Base revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation and problem statement

The Common C runtime serialized every native transaction phase through one `atomic_flag` spinlock. Envoy's Go adapter and Traefik's native and HTTP authorization services added their own broad locks. Under parallel load, independent requests therefore waited for one another.

## Acceptance criteria

Independent transactions can overlap in native evaluation; one transaction's phases and cleanup remain ordered. Shared event records retain a contiguous integrity chain and fallback transaction IDs remain unique. Native builds and bounded functional tests pass. This change does not assert host throughput, CRS capacity or production timeout behavior.

## Implementation decision and rationale

Remove the Common operation lock from native phases and use a blocking mutex only around the shared JSONL event sink and hash chain. Allocate fallback IDs with an atomic counter. Require adapter ownership of each transaction and completion of all transactions before runtime destruction. Envoy uses a cancelable per-transaction gate and a short engine mutex for registration and lifetime. Traefik's engine worker owns each session; its HTTP authorization path gates only shared trusted-binding and companion callbacks. The MRC1 Common backend allows callbacks for independent sessions to overlap.

An expired duplicate response-companion CLAIM must leave an actively leased transaction intact. Check lease ownership before expiry handling. The provenance readiness flag is published atomically across Traefik threads.

## Changed files

- `common/runtime/msconnector_runtime.c`, `.h`, `http_authorization_service.c`, and `response_companion_transport.c`, `.h`.
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`.
- `connectors/traefik/src/traefik_engine_service.c` and `traefik_forwardauth_service_main.c`.
- Paired Common, Envoy and Traefik documentation and this Change Record.

Durable regression tests belong to the separate Framework repository and its own PR. The Parent Framework gitlink remains unchanged.

## Commands executed

The controlled Common probe built the actual base and candidate C runtimes against system libModSecurity and executed overlap, allow/block, native lifecycle and duplicate-CLAIM checks. Two repetitions of 400 complete transactions per worker count followed 100 warmups with 1,000 synthetic phase-1 URI regex pass rules and one block rule. The candidate's Envoy composite, Traefik forwardAuth and Traefik engine builds passed. The pinned Framework Traefik native and protocol runtime tests passed. Parent bilingual documentation and Framework documentation checks passed. The Framework companion's selected `common` group passed 7/7 executions against both the clean Parent base and B1 candidate.

## Security impact

The global engine spinlock no longer turns one expensive transaction into a runtime-wide stall. Per-transaction ownership and registered lifetime prevent concurrent mutation or destruction of a live transaction. The lease-order fix closes an expired-CLAIM path that could detach an in-use transaction after parallel callbacks were enabled. Event writes and integrity hashes remain serialized; failure decisions stay on the existing fail-closed paths.

## Runtime evidence

The base failed deterministic independent-phase overlap and expired duplicate-CLAIM lease checks; the candidate passed both, plus real native lifecycle and allow/block controls. In the synthetic benchmark, mean completed transactions per second at 1/2/4 workers were 375.666/469.094/382.646 on the base and 328.615/669.202/1440.624 on the candidate. All 12 measured runs completed 400 transactions with zero errors. The probe and raw measurements are task-owned external evidence under `/var/tmp/codex/ModSecurity-conector/runs/b1-parallel-runtime-20261129/common-probe/`.

## Known limitations

The benchmark uses synthetic rules on a shared build host, so absolute timing varies and it is not a CRS or real Envoy/Traefik host test. The initial external duplicate-CLAIM probe checks lease metadata without a native transaction pointer; the Framework follow-up tests the live-pointer path. An event file was disabled in the initial benchmark. No capacity, latency percentile or 5xx reduction for production hosts is claimed. The Parent still pins an older Framework revision whose event-sink fixture extracts the removed `runtime_operation_lock`; its focused run against this candidate failed at test setup. The companion Framework PR repairs this while remaining compatible with the old Parent. Parent CI needs an authorized Framework integration and later gitlink update before that selected check can pass.

## Remaining risks

libModSecurity and adapter integrations still require current-head CI and real-host load qualification before operational capacity changes. The separate Framework PR must be reviewed independently; this Parent PR does not update its pinned gitlink. Until that dependency is integrated, the Parent PR remains a draft with a known pinned-test failure.

## Checks not run and rationale

The user suspended all local Sonar work for this task; no local Sonar pass is claimed. Envoy and Traefik host binaries were unavailable locally, so their host-level latency and timeout behavior was not measured. The pinned Framework event-sink test was run and failed at setup as described above; it is not recorded as passing. PR CI results are reported separately after publication.

## Final diff and review status

Review covered Common state ownership, every removed engine lock site, Envoy lifetime/cleanup, Traefik worker and callback paths, the lease-order change, and the final diff. The task branch and PR retain the Parent Framework gitlink at its base revision. Final validation and PR head are reported in the PR and task plan.
