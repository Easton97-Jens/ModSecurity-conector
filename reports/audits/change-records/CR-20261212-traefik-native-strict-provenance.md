# Change Record: CR-20261212-traefik-native-strict-provenance

**Language:** English | [Deutsch](CR-20261212-traefik-native-strict-provenance.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-traefik-native-strict-provenance |
| Date (UTC) | 2026-12-12 |
| Base revision | `9edd9f413408cf36de384a46cf91d21527e7cbf0` |

## Motivation and problem statement

Parent PR #516 merged the fixed Common error labels on 2026-12-12 at 05:40:10 UTC (merge commit 4a2a7872464227a7318bdfc608c4264385053315). The later Traefik Native H1 Strict work exposed a separate gap: a requested P4 abort was not evidence that the host actually closed its connection. Native and MRC1 builds also lacked a bounded, independently checkable source/build receipt.

## Acceptance criteria

A Strict P4 abort must be acknowledged only after the actual H1 connection is closed, with matching run, transaction, rule, phase and status. An unexecuted or mismatched outcome must fail. Product and test fixtures use wire phase 5 for P4 and reject phase 4 for P3. Native Engine and MRC1 forwardAuth builders must emit source-bound, role-bound build receipts without claiming runtime loading or implicit linker-input coverage. The complete Chat 07 host matrix, all required tests, exact-head CI and six Parent SonarCloud zero-issue/zero-hotspot checks remain release conditions.

## Implementation decision and rationale

The Native middleware hijacks and closes the real H1 connection before sending a CONNECTION_ABORT outcome on the existing UDS transaction. A bounded independent context permits acknowledgement after request cancellation. The C service requires effective Strict mode, H1, a started response, a pending disruptive P4 decision and unchanged visible status; it derives identity from service state and clears pending state to reject duplicates. The Go client validates the exact acknowledgement before FINISH and DESTROY while preserving ResponseIncomplete and ResponseEOS=false. The shared P4 wire phase is 5. The Go behavioral test belongs to the Framework overlay and is bound there as a test source.

Both build scripts export their selected private build root and invoke a focused helper that reconstructs trusted compile and link roles, inputs, outputs, producer path and command provenance. The helper uses anchored private directory descriptors for receipts, binds the executing checkout, removes verified stale outputs before each compiler invocation and requires a newly produced output after exit 0. Receipts bind run and revisions, retain hashes and explicitly mark loaded runtime identity and implicit linker inputs as unattested. They do not promote a build to host proof.

## Changed files

- connectors/traefik/native_middleware/engine_uds.go
- connectors/traefik/native_middleware/middleware.go
- connectors/traefik/src/traefik_engine_protocol.h
- connectors/traefik/src/traefik_engine_service.c
- connectors/traefik/tests/traefik_engine_protocol_test.c
- connectors/traefik/build/build-connector.sh
- connectors/traefik/build/build-engine-service.sh
- connectors/traefik/build/build-provenance.py
- connectors/traefik/tests/test_build_provenance.py
- this English/German Change Record pair

## Commands executed

Manual SSH Sonar Secrets scans of changed files and examined logs returned exit 0. Pinned Go 1.27.4 module tests and race tests passed with 23 executed behavioral subcases and no skips; go vet exited 0. The direct C17 warnings-as-errors protocol binary passed 77/77 cases after correcting an initial P4 fixture error. Twenty adversarial build-provenance tests passed, including a real version-only linker invocation that exits 0 without producing a new binary; the hardened helper rejects that path. Real Native Engine and MRC1 forwardAuth builds exited 0 with 63 and 67 compile/link commands, respectively. Parent make test-engine-service exited 0, including the actual UDS service and negative cleanup/deadline cases. Two Go overlay package runs against real C services, Reject and ProcessPartial, each exited 0 for Go and service with 101 PASS lines, no SKIP or FAIL, and removed private sockets. These are local dirty-worktree results from task run t07-resume-20261211; the early Parent Go test was subsequently moved into the Framework overlay. Final clean-revision retakes remain required.

## Security impact

The H1 abort acknowledgement is restricted to the service's own pending Strict P4 decision. Failed close, foreign transaction, wrong phase, Safe/Off and duplicate outcomes cannot confirm it. The build verifier rejects untrusted or ambiguous role and input claims. Neither change weakens validation, logging redaction or Quality Gates.

## Runtime evidence

The Go test uses a real net/http server: visible status 200 and delivered body bytes are followed by io.ErrUnexpectedEOF when the H1 connection closes. The C protocol test verifies the exact service acknowledgement and rejection paths. Real builds and service-backed Go overlays ran locally. A canonical Traefik Strict host receipt on the final immutable revisions is still required; an earlier Safe host pass cannot attest Strict.

## Known limitations

Current results are bound to modified worktrees on the Parent PR #534 branch based on 9edd9f41 and Framework PR #246 branch based on a3802d73. Build receipts explicitly set worktree_dirty=true, runtime_loaded_attested=false and implicit_linker_inputs_attested=false. A preliminary Parent PR #534 Cloud analysis on bc1a7186 had Quality Gate ERROR and 18 new open or confirmed issues; local corrections have not yet received a fresh Cloud analysis. No final-head host, CI or Cloud null result exists for this change. The full Chat 07 closure still has unresolved mappings and missing independent proof adapters.

## Remaining risks

A host-level Strict H1 close/ACK mismatch or incomplete process/config provenance may appear in the final matrix. These must remain failures until observed and corrected. Framework and Parent master move independently, so final receipts must bind exact integrated revisions.

## Checks not run and rationale

Final clean-head Go/C/build/selftest/overlay retakes, Native H1 Safe/Strict and other required host profiles, complete closure bundle with NOT_EXECUTED=0, new PR CI and all six current Parent SonarCloud analyses are pending. They are required before merge; intermediate passing checks do not replace them.

## Final diff and review status

Security review found and reproduced a stale-output false-PASS defect in the build verifier; the helper now invalidates an existing output before execution, and an independent follow-up review found no further substantiated issue. The present diff and tests are intermediate. Final diff, Secrets, documentation, CI, Cloud and host review are still required. This record makes no full Chat 07 completion or merge claim for the new change.
