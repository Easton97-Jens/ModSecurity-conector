# Change Record: CR-20261129-traefik-phase4-host-closure

**Language:** English | [Deutsch](CR-20261129-traefik-phase4-host-closure.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-traefik-phase4-host-closure |
| Date (UTC) | 2026-11-29 |
| Base revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation and problem statement

The native plugin rejected `phase4Mode=off` and defaulted to Safe. Classic MRC1 ForwardAuth could admit Strict although its observer only acknowledged late rule decisions as log-only. The MSC2 wrapper could complete an HTTP entity after a technical response, Outcome or Finish failure, including the request-terminal Finish branch. A response handler that wrote nothing could also leave a failed Claim, response-header or commit exchange as an implicit HTTP 200.

## Acceptance criteria

Native configuration accepts `off`, `safe` and `strict`, defaults to `off`, and retains native inspection. Classic MRC1 rejects Strict during `--check-config` and before HTTP/provenance listeners. MSC2 technical failures after commitment prevent a normal entity terminator; no-write failures before commitment return 503 with cleared original headers; valid Safe log-only and successful Finish controls remain healthy. Each runtime claim retains its actual host, adapter, source and transport scope.

## Implementation decision and rationale

Keep the native Off behavior on the existing intervention path. Copy the classic MRC1 route profile locally and remove its Strict postcommit capability without changing the shared registry used by MSC2. Apply transaction-profile admission in the common authorization config check and preflight the classic route before its provenance listener. Preserve MSC2 Outcome/Finish exchange errors and require an Allow acknowledgement, including request-terminal Finish; propagate committed errors through `http.ErrAbortHandler`. Apply the precommit error replacement after finalization as well, so a no-write handler cannot bypass the 503 path. Document the native streaming ReverseProxy boundary: real libmodsecurity P4 evaluation occurs at EOS after response commitment, so its synthetic precommit writer branch is not a real-host P4 body-deny qualification.

The classic preflight now uses explicit `while` index steps that preserve consumed `--config` arguments, including duplicate options. Its runtime-create failure emits the fixed classification `traefik config/start failed` rather than untrusted configuration/path error text. This prevents CR/LF or terminal-control bytes in that error buffer from reaching the new diagnostic sink.

## Changed files

`common/runtime/http_authorization_service.c`; `connectors/traefik/src/traefik_forwardauth_service_main.c`; `connectors/traefik/native_middleware/middleware.go`; `connectors/traefik/composite_middleware/middleware.go`; `connectors/traefik/README.md` and `README.de.md`; `connectors/traefik/native_middleware/README.md` and `README.de.md`; this Change Record pair. Regression overlays, host runners, inventory bindings and their records belong to the separate Framework checkout. The Parent gitlink is unchanged; MRTS is read-only.

## Commands executed

The coordinator retained exact commands and exits in the task run. Native Go overlay: 219 PASS with one historical body-policy skip; separate real Common/libmodsecurity UDS runs subsequently exercised the unchanged body-policy test with Reject and ProcessPartial, each ten PASS nodes and no skip. Composite Go overlay after the request-terminal and no-write fixes: exit 0, 49 PASS nodes, no skip; its focused failing-before/passing-after HTTP/private-UDS control covers lost, rejected and wrong-opcode Finish acknowledgements. The no-write regression reproduced three implicit HTTP 200 responses before the fix; Claim, response-header and commit failures return 503 with cleared headers afterward. Compiled MRC1 admission regression: twelve mode/startup combinations PASS. Native H2 contract suite and documentation/generator checks are recorded in the Framework Change Records. `ci/tools/new-change-record.py check` passed the record structure contract. The migrated Framework `check-bilingual-docs.py` passed for the Parent documentation; the old Parent checker path is absent. `git diff --check` passed. These documentation checks do not validate runtime evidence.

Follow-up compiled checks preserve the selected configuration pointer and return value across 960800 argument sequences for the S886 loop cleanup. The S5145 regression first failed because synthetic CR/LF/ESC bytes appeared in stderr, then passed after the diagnostic fix: serve with active provenance returns failure, starts no listener or profile, and emits exactly `traefik config/start failed` plus LF. All twelve existing admission combinations also passed with C17 `-Wall -Wextra -Werror`. Receipts `s886-remediation/result.json` and `s5145-remediation/result.json` retain the exact wrapped commands, source hashes and preparation failures. These are extracted-production C contracts, not host or hosted-gate results.

## Security impact

Technical postcommit failures no longer appear as successful HTTP completion; no-write precommit failures no longer become implicit HTTP 200. Unsupported classic MRC1 Strict fails before traffic. No authentication, private UDS admission, frame limit, timeout or cleanup control is relaxed. Off retains native inspection rather than universally allowing a response. Response MIME selection and Reject/ProcessPartial limits remain libmodsecurity rule directives; host buffers and transport limits remain distinct. Strict may terminate framing after all payload bytes have already crossed the wire, so no withheld-body guarantee is claimed.

The additional classic preflight diagnostic no longer includes caller-influenced configuration/path error details. A startup-argument-to-error-buffer-to-stderr flow was demonstrated; remote HTTP reachability or a lower-privilege actor boundary was not established. The fixed diagnostic closes that new sink without changing admission, listener ordering or error status.

## Runtime evidence

The delivery branch starts at Parent `252991a5aeb045683d0b0bc14ce44894658a9005`; the retained runtime receipts were produced from the original development base `0c2698a2f75993510be85403827524f3d1958b77`. Their recorded source hashes qualify those tested source bytes, not a future delivery commit SHA. Task receipts retain separate layers. `mrc1-h1-next/build/{off,safe}/result.json` reports eight real Traefik H1 diagnostic P1–P4 cases per mode, P1/P2 denial without protected upstream dispatch, P3 denial before the original entity, late P4 native deny/sentinel correlation and same-connection followup. `native-h2-audit-cleanup-final/verification.json` reports 2/8/2 PASS across Off/Safe/Strict, with 171 verified source files, verified TLS 1.3/ALPN h2 and transaction-bound native P4 sentinel evidence. Strict target stream 3 returns HTTP 200/33 bytes then RST_STREAM code 2; peer and followup complete on the same connection. Native audit match values are checked from a private bounded log and removed before PASS; retained evidence is explicitly derived rule/transaction/count/hash metadata. `msc2-h2-no-write-final/final-verification.json` reports eight PASS with exit 0 after the no-write fix, 182 stable source hashes, healthy peer/followup streams and successful process/socket/port cleanup. Its fresh service binary has SHA-256 `eb7a4eb76a843554afc7a1c81b6ea1b2cbaf1c2aff28de5386a4a77c2695f1d4`; Strict resets target stream 3 with code 2. Those eight MSC2 host cases do not inject lost ACKs; that regression is the Go HTTP/private-UDS layer. `native-h1-final-next/final-summary.json` reports baseline, Off, Safe retry, Strict and CRS retry PASS with a stable 165-file source closure and stopped processes. The initial Safe replay failed at the readiness EOF oracle before any native P4 decision and is retained. Direct probes are diagnostic.

The subsequent parser and diagnostic follow-ups change `connectors/traefik/src/traefik_forwardauth_service_main.c`. It belongs to the earlier Native-H2 171-file closure, so those receipts no longer match all current source bytes (the parser follow-up already reduced the match to 170/171). The earlier MRC1 host receipts also predate these changes. Their original run/source identity remains historical; the new compiled admission/injection checks do not renew host qualification.

## Known limitations

`full-lifecycle-traefik-native` canonical acceptance remains incomplete. `canonical-native-resume/result.json` records a terminal 600-second preparation timeout with exit 124, manifest `NOT_EXECUTED`, host/libmodsecurity `not_provisioned` and a zero-byte component snapshot. No host start, client request or case result was produced; source guards were not bypassed. Classic MRC1 has a generic wrapper, but its new diagnostic payload is not a complete collector-compatible canonical P1–P4 contract; no MRC1 canonical PASS is claimed. Native P4 body denial before commit is not reachable on the tested streaming ReverseProxy route. Engine MIME/limit host matrices, all transport combinations, CRS canonical qualification and final clean-revision delivery remain separate gaps.

## Remaining risks

The original development Parent and Framework worktrees were uncommitted when the retained runtime receipts were produced, and those receipts explicitly record dirty state. The separate delivery checkout was committed and clean at first publication; documentation updates for this record do not create a new canonical host qualification. Framework tests remain in [Framework Draft PR #200](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/200) and are not delivered through a new Parent gitlink. The common authorization config-check change affects other callers and requires their applicable current-revision validation before broad delivery. Source hashes establish local tested inputs; they do not establish a clean canonical revision pair, production readiness or a global capability promotion.

## Checks not run and rationale

Hosted checks on Parent `111e99100fd3af89d31bc20cd8a2a2db2d3e61e6` removed the S886 issue and passed the main project Quality Gate. The separate native Traefik ForwardAuth target failed its Quality Gate with S5145 at the new preflight stderr sink (`new_security_rating=2`, threshold `1`; other four returned conditions OK, none ignored). That result blocks verification despite the successful main gate. This follow-up includes diagnostic hardening and its regression; its committed head must pass the applicable hosted checks and target gate. This record does not itself certify that hosted outcome. Final clean-pair canonical acceptance has not run. The user explicitly suspended all local Sonar/hook work; no local Sonar result is claimed. A final canonical PASS still requires an authorized clean Parent/Framework candidate pair and successful component preparation and host execution.

## Final diff and review status

The isolated delivery branch `codex/chat07-traefik-20261129` is based on Parent `252991a5aeb045683d0b0bc14ce44894658a9005`. Its first commit `a24a4ad5e81457d40e70ed96e8a543a73db6c171` was pushed and opened as [Parent Draft PR #470](https://github.com/Easton97-Jens/ModSecurity-conector/pull/470); that head was observed open and mergeable, with local, remote-branch and PR-head SHAs equal. The separate [Framework Draft PR #200](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/200) contains the new regression tests and runners. The original development base was Parent `0c2698a2f75993510be85403827524f3d1958b77` with Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`; the original receipts retain that binding. The Parent gitlink remains `987cd75434a7fd46d18b5140cc35e45ec36a57c7`; no merge or gitlink update occurred. After the first delivery commit, record follow-up `53238d480f0ebead5ae6c15b7c9968c4fd0066ce` and S886 parser cleanup `111e99100fd3af89d31bc20cd8a2a2db2d3e61e6` were pushed normally. The hosted native Traefik ForwardAuth check at the latter head failed S5145; diagnostic hardening, regression and this record update form the next follow-up commit. The described local checks passed; all applicable hosted delivery gates must be read again after the next push. Focused regressions and source review support the bounded fixes; full Chat 07 acceptance remains incomplete.
