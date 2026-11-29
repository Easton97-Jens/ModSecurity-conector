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
- `modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json`, and the generated Framework version projections in 22 Parent workflows.

Durable regression tests belong to the separate Framework repository. Framework PR [#201](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/201) was squash merged into Framework `master` as `801389bfc7973d771b32be758c2babe19a7c92f0`. This Parent change advances its Framework gitlink and associated version projections to that merged commit.

## Commands executed

The controlled Common probe built the actual base and candidate C runtimes against system libModSecurity and executed overlap, allow/block, native lifecycle and duplicate-CLAIM checks. Two repetitions of 400 complete transactions per worker count followed 100 warmups with 1,000 synthetic phase-1 URI regex pass rules and one block rule. The candidate's Envoy composite, Traefik forwardAuth and Traefik engine builds passed. The pinned Framework Traefik native and protocol runtime tests passed. Parent bilingual documentation and Framework documentation checks passed. The Framework companion's selected `common` group passed 7/7 executions against both the clean Parent base and B1 candidate.

Parent `master` change #469 was merged into the B1 branch as `06bdc546f21612c31d7a15bcd96f9b759534f080`. The combined B1/B5 runtime passed the independent-phase overlap, expired leased duplicate-CLAIM, MRC1 release/reuse and native lifecycle checks. The bounded B5 capacity probe passed 65 claimed transactions, the 128-active limit, slot reuse/replay and shutdown owner-drain/retry checks. These checks cover the combined source behavior; they do not establish production capacity.

With the merged Framework revision pinned, the selected Parent `common` inventory passed 7/7 executions (10 cases), including both previously broken event-sink fixtures. The native parallel probe passed 1/1 against the combined B1/B5 source. Framework #201's final PR head later finished with 12 successful checks, three advisory skips, a passing SonarQubeCloud Quality Gate and zero open findings.

## Security impact

The global engine spinlock no longer turns one expensive transaction into a runtime-wide stall. Per-transaction ownership and registered lifetime prevent concurrent mutation or destruction of a live transaction. The lease-order fix closes an expired-CLAIM path that could detach an in-use transaction after parallel callbacks were enabled. Event writes and integrity hashes remain serialized; failure decisions stay on the existing fail-closed paths.

## Runtime evidence

The base failed deterministic independent-phase overlap and expired duplicate-CLAIM lease checks; the candidate passed both, plus real native lifecycle and allow/block controls. In the synthetic benchmark, mean completed transactions per second at 1/2/4 workers were 375.666/469.094/382.646 on the base and 328.615/669.202/1440.624 on the candidate. All 12 measured runs completed 400 transactions with zero errors. The probe and raw measurements are task-owned external evidence under `/var/tmp/codex/ModSecurity-conector/runs/b1-parallel-runtime-20261129/common-probe/`.

## Known limitations

The benchmark uses synthetic rules on a shared build host, so absolute timing varies and it is not a CRS or real Envoy/Traefik host test. The initial external duplicate-CLAIM probe checks lease metadata without a native transaction pointer; the Framework follow-up tests the live-pointer path. An event file was disabled in the initial benchmark. No capacity, latency percentile or 5xx reduction for production hosts is claimed. The earlier Parent pin's event-sink fixture extracted the removed `runtime_operation_lock` and failed at setup. Merged Framework PR #201 repairs that fixture while retaining compatibility with the old Parent; fresh Parent CI with the updated pin remains pending.

## Remaining risks

libModSecurity and adapter integrations still require current-head CI and real-host load qualification before operational capacity changes. Framework #201 was merged under the user's explicit permission to proceed before its current-head CI finished; those final PR-head checks later passed. Parent PR [#471](https://github.com/Easton97-Jens/ModSecurity-conector/pull/471) remains a draft pending fresh CI and SonarQubeCloud results for the updated Parent head. No Sonar finding classification or Quality Gate was changed to obtain a pass.

## Checks not run and rationale

The user suspended all local Sonar work for this task; no local Sonar pass is claimed. Envoy and Traefik host binaries were unavailable locally, so their host-level latency and timeout behavior was not measured. Fresh Parent CI and SonarQubeCloud results after the Framework pin update are reported separately in the PR and task plan; earlier results are not promoted to verification of that new head.

## Final diff and review status

Review covered Common state ownership, every removed engine lock site, Envoy lifetime/cleanup, Traefik worker and callback paths, the lease-order change, integration with #469, and the final diff. The Parent Framework pin targets merged Framework commit `801389bfc7973d771b32be758c2babe19a7c92f0`. Final validation and PR head are reported in the PR and task plan.
