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

Both build scripts export their selected private build root and invoke a focused helper that reconstructs trusted compile and link roles, inputs, outputs, producer path and command provenance. The helper opens each validated path component from the literal root directory through its existing directory descriptor, rejects symlink components with O_NOFOLLOW, and checks receipt-directory ownership and mode on the opened descriptor. Receipt operations accept a validated single-component name. The helper also binds the executing checkout, removes verified stale outputs before each compiler invocation and requires a newly produced output after exit 0. Output-root selection is a separate bounded helper. Receipts bind run and revisions, retain hashes and explicitly mark loaded runtime identity and implicit linker inputs as unattested. They do not promote a build to host proof.

## Changed files

- common/runtime/msconnector_runtime.c
- common/runtime/msconnector_runtime.h
- common/tests/runtime_companion_capacity_test.c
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

Manual SSH Sonar Secrets scans of changed files and examined logs returned exit 0. Pinned Go 1.27.4 module tests and race tests passed with 23 executed behavioral subcases and no skips; go vet exited 0. The direct C17 warnings-as-errors protocol binary passed 77/77 cases after correcting an initial P4 fixture error. Twenty adversarial build-provenance tests passed, including a real version-only linker invocation that exits 0 without producing a new binary; the hardened helper rejects that path. Real Native Engine and MRC1 forwardAuth builds exited 0 with 63 and 67 compile/link commands, respectively. Parent make test-engine-service exited 0, including the actual UDS service and negative cleanup/deadline cases. Two Go overlay package runs against real C services, Reject and ProcessPartial, each exited 0 for Go and service with 101 PASS lines, no SKIP or FAIL, and removed private sockets. These are local dirty-worktree results from task run t07-resume-20261211; the early Parent Go test was subsequently moved into the Framework overlay. The subsequent component-validation follow-up passed 25/25 provenance tests without skips, Ruff and McCabe with a limit of 15, and real Native Engine and MRC1 forwardAuth builds with exit 0. Those follow-up builds used a dirty worktree. Final clean-revision retakes remain required.

## Pending local runtime-value receipts

The local Parent follow-up copies parsed and defaulted scalar values from the successfully created C Runtime without rereading its source configuration. The Engine emits a bounded stdout receipt bound to its run and PID; full configuration, rule loading and Include closure remain explicitly unattested. The optional Plugin constructor receipt binds the actual normalized configuration to its selection digest, run and PID in a fresh private file created with O_EXCL and mode 0600. Text configuration values appear only as hashes; provider configuration, host protocol and Engine rule loading remain unattested.

On isolated Parent basis a401f3b6 with the local patch, the Common C unit runner in MODE=all passed all four binaries both normally and with ASan/UBSan: eight successful executions, including Traefik 78/78, HTTP authorization 31/31, HAProxy 77/77 and the Runtime snapshot/capacity assertions. The constructor Go tests passed normally and with the race detector, each with 10 tests plus 20 subcases and zero skips; go vet exited 0. Logs are retained under task t07-resume-20261211 in parent-runtime-config-snapshot/unit-all.log and plugin-constructor-receipt-file-v3/{normal,race,vet}.log.

These results apply to the isolated basis plus local modifications. Final clean Parent revision, build, Traefik/Yaegi host execution and Cloud analysis remain unverified for this follow-up. Neither receipt satisfies the complete Chat 07 host, effective-configuration or rule-loading proof by itself.

## Security impact

The H1 abort acknowledgement is restricted to the service's own pending Strict P4 decision. Failed close, foreign transaction, wrong phase, Safe/Off and duplicate outcomes cannot confirm it. The build verifier rejects untrusted or ambiguous role and input claims. Neither change weakens validation, logging redaction or Quality Gates.

## Runtime evidence

The Go test uses a real net/http server: visible status 200 and delivered body bytes are followed by io.ErrUnexpectedEOF when the H1 connection closes. The C protocol test verifies the exact service acknowledgement and rejection paths. Real builds and service-backed Go overlays ran locally. A canonical Traefik Strict host receipt on the final immutable revisions is still required; an earlier Safe host pass cannot attest Strict.

## Known limitations

The listed interim results span earlier modified Parent and Framework worktrees. The component-validation follow-up ran on Parent head 88467c87 with local modifications and Framework pin 5b17c4af. Build receipts explicitly set worktree_dirty=true, runtime_loaded_attested=false and implicit_linker_inputs_attested=false. The Parent PR #534 main-project Cloud analysis on 88467c8772e1fd289dd2e08f615fe50a2e4a4402 still had Quality Gate ERROR and five new open issues: four pythonsecurity:S8707 path findings and one python:S3776 complexity finding. The local component-validation and output-root follow-up addresses those findings; its Cloud result remains pending. No final-head host, CI or Cloud null result exists for this change. The full Chat 07 closure still has unresolved mappings and missing independent proof adapters.

## Remaining risks

A host-level Strict H1 close/ACK mismatch or incomplete process/config provenance may appear in the final matrix. These must remain failures until observed and corrected. Framework and Parent master move independently, so final receipts must bind exact integrated revisions.

**Current PR-head follow-up (2026-12-12 UTC)**

On clean Parent PR #534 head `156ca5bb`, the Common C unit suite passed all four binaries in normal and ASan/UBSan modes (eight executions), Parent provenance tests passed 25/25, and the real Native Engine product build finished with 63 compile/link commands, Exit 0, and a receipt binding the clean checkout at start and end. All 59 executed GitHub checks on that head succeeded; five conditional jobs were skipped. All six required Parent SonarCloud Quality Gates reported OK and the five Native targets each had zero new OPEN/CONFIRMED issues. The main project still had one open C S3358 issue in the protocol test, so this head did not meet the required zero finding condition. The local C test expression is now simplified; its final tests and fresh Cloud result are pending. The `156ca5bb` Engine's live library mapping uses the pinned `libmodsecurity.so.3` with bytes equal to the selected `libmodsecurity.so` link input but a distinct inode. The Framework observer correction and a new canonical Native H1 Safe host run are required before a host claim. No complete Chat 07 bundle or merge is claimed.

## Checks not run and rationale

Final clean-head Go/C/build/selftest/overlay retakes, Native H1 Safe/Strict and other required host profiles, complete closure bundle with NOT_EXECUTED=0, new PR CI and all six current Parent SonarCloud analyses are pending. They are required before merge; intermediate passing checks do not replace them.

## Final diff and review status

Security review found and reproduced a stale-output false-PASS defect in the build verifier; the helper now invalidates an existing output before execution, and an independent follow-up review found no further substantiated issue. A separate review of the component-validation follow-up found no confirmed path-traversal, TOCTOU, descriptor-leak or false-PASS defect; fresh Cloud analysis must still verify the reported findings. The present diff and tests are intermediate. Final diff, Secrets, documentation, CI, Cloud and host review are still required. This record makes no full Chat 07 completion or merge claim for the new change.
