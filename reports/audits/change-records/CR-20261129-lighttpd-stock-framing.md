# Change Record: CR-20261129-lighttpd-stock-framing

**Language:** English | [Deutsch](CR-20261129-lighttpd-stock-framing.de.md)


## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-lighttpd-stock-framing |
| Date (UTC) | 2026-11-29 |
| Base revision | `6e4b4791e84070e3c4b44bee4a6161450387b46f` |

## Motivation and problem statement

The Stock Sidecar used strtoull for Content-Length, accepting signed representations that differ from Common parsing, and rejected every body-bearing backend response without Content-Length with 502. The user selected close-delimited response support first.

## Acceptance criteria

Reject signed or overflowing Content-Length before unsafe forwarding; accept normal HTTP header whitespace and valid decimal values. Stream valid close-delimited final responses to clean EOF, finish P4 once, preserve no-body status/method rules, and keep timeout/socket errors distinct from EOS. Transfer-Encoding: chunked remains rejected.

## Implementation decision and rationale

A second PR #472 follow-up makes the receive helper state pointer const, reflecting that it only reads exchange state. The preceding 75a1e550 head had a green exact-head C++17 gate but one c:S995 issue on this parameter; the type qualifier introduces no runtime behavior change. Fresh current-head Cloud readback remains required.

PR #472 follow-up: SonarCloud reported c:S3776 for sidecar_read_response_body (28 versus 25). A framing-specific receive helper now selects bounded Content-Length reads or clean-EOF reads. The response loop preserves the same absolute deadline, upstream-error classification, clean EOF handling, append/forward ordering and byte accounting. This is a structural refactor; fresh Cloud analysis must verify the issue is gone.

Use the Common Content-Length parser for request and response fields. Other Sidecar decimal inputs use checked digit accumulation. Distinguish clean EOF in the response receive path and use the existing bounded chunk loop for unknown-length identity bodies. Preserve Connection: close and the absence of Content-Length; add no full-response buffer.

## Changed files

Parent: connectors/lighttpd/stock_sidecar/stock_sidecar.c, connectors/lighttpd/stock_sidecar/README.md and README.de.md, plus this Change Record pair. External test dependency: focused tests in the separate Framework repository; its source and delivery remain Framework-owned.

## Commands executed

The c:S995 const-only follow-up passed another C17/-Werror build and 10 focused real-C tests in 18.491 seconds with no skips: numeric Content-Length, permitted OWS, chunked rejection, clean/empty close-delimited completion, timeout, continuously readable deadline, reset, HEAD/no-body and 304 metadata semantics. The prior 70-pass/one-skip complete Stock module result remains bound to the structural refactor above; no full-suite rerun is claimed for the qualifier-only change.

The PR #472 structural follow-up passed a fresh C17/-Werror Stock build and the explicitly selected on-demand Stock contract/catalog modules: 71 tests in 104.129 seconds, 70 passed and one service-UID namespace skip. The first setup attempt lacked its output directory; the next default-discovery attempt correctly rejected the old nested Framework source digest. The final on-demand run exercised the changed C source without changing that default admission guard. Bilingual documentation, Change Record structure and diff checks passed.

Current-base preparation repeated the C17/-Werror Stock build, patch dry-run/application, fresh patched core/module build, exact-pinned Framework host configuration check, bilingual/path/link checks and Change Record structure check successfully. The native metadata drift check passed. The initial capability check rejected the newly accurate implemented_not_asserted states because its Framework host-model table still required not_implemented; the updated separate Framework candidate subsequently passed the native capability check (six connectors, 60 capabilities). The Parent pin is unchanged at this preparation stage. govulncheck provisioning again reported its existing module checksum mismatch; no security-tool pass is claimed.

The candidate was transplanted from its original `0c2698a2f75993510be85403827524f3d1958b77` base onto the current delivery base above. The newer master commits do not overlap these changed paths. The Framework pin remains `987cd75434a7fd46d18b5140cc35e45ec36a57c7` until separate Framework delivery. Historical runtime receipts below retain their original source composition and do not qualify this new base.

The Parent build-lighttpd-stock-sidecar target passed with C17 and -Werror in the external stock-fixed1 build root using the existing ModSecurity SDK. Eleven focused real-C Sidecar loopback tests passed: 10/10 in stock-framing-final.log and the synchronized reset case 1/1 in stock-close-reset-test-v3.log. The final combined Stock Framework test modules passed 70 tests with one service-UID test skipped because of the local user namespace mapping (stock-all-final.log, 71 total). This includes the full Sidecar loopback class, Launcher/Source contract classes and four new official Strict-catalog checks. The standalone C harness was linked to the Common headers implementation. Parent check-bilingual-docs, check-doc-links, Change Record structure and diff checks passed; govulncheck provisioning emitted a nonfatal checksum warning and is not reported as passed.

## Security impact

Numeric framing rejects signs and overflow at parsing instead of relying on spool admission. Duplicate lengths and unsupported transfer coding remain fail-closed. One exchange per connection and Connection: close remain enforced. No request-smuggling exploit is claimed. Local Sonar is suspended by explicit user instruction; no new scan pass is asserted.

## Runtime evidence

Fresh bounded diagnostics on delivery base 6e4b4791 with dirty candidate source and Framework 987cd754 repeated the genuine Stock host plus freshly built Sidecar under UID/GID 33: both modes passed P1–P3 403, P4 200 with 15/15 bytes, and follow-up 200/20; Safe logged log_only and Strict abort_connection. The fresh patched host/module repeated Safe 49/49, Strict 21/49 then EOF, prefix before tail, native Reject 65535/65537 in both modes, and follow-up 200/28. Same-context native preflights passed; cleanup stopped all task hosts and removed the Stock spool. Receipts retain source/binary hashes under external run lighttpd-delivery-20261129/parent-agent. These are bounded diagnostics with canonical_qualification=false and no Stock operator attestation.

The eleven focused tests executed the real C Sidecar with a private synthetic backend. They cover signed/overflowing Content-Length rejection, permitted header whitespace, clean close-delimited EOS and follow-up traffic, empty/no-body cases, preserved chunked rejection, the absolute deadline, and a synchronized upstream reset. Deadline expiry and reset do not fabricate a P4 EOS or successful P4 rule event. A separate bounded real Stock Lighttpd 1.4.85 host regression with the new Sidecar binary (SHA-256 aa62ca450ea4ec747bf2fbd021e464e432d635bc99db28ae8baad748a57ec154) passed its native same-context preflight under UID/GID 33: Safe and Strict each produced P1–P3 403, P4 200 with all 15 declared body bytes, and a healthy 200 follow-up. Safe recorded log_only, Strict recorded abort_connection; host and Sidecar were stopped and the private spool removed. Evidence: stock-fixed1-regression4/review.json in the external host run root. The genuine static-file backend sends Content-Length; close-delimited behavior is evidenced by the actual-C component tests. This bounded run is not official qualification and has no independent operator attestation.

## Known limitations

Transfer-Encoding: chunked, TLS, H2 and connection reuse are outside this change. Clean close-delimited EOF cannot prove that an origin intended to send more bytes. P4 runs at EOS after already forwarded bytes; Strict cannot retract those bytes.

## Remaining risks

A backend that never closes is bounded by the existing absolute exchange deadline. Reset/timeout must not be interpreted as clean EOS. Genuine Stock-host admission still requires independent operator artifact attestation.

## Checks not run and rationale

Full canonical Stock-host qualification has not run because independent operator attestation is absent. PR #472 at ad4b6b62073a647a1d9497525224836b8f06affa had a green C++17 Quality Gate and one open PR-specific c:S3776 issue. The follow-up requires fresh current-head CI and SonarCloud readback. The service-UID Loopback test was skipped under the local user namespace mapping; the separate real-host run exercised UID/GID 33 after a native preflight. Local Sonar remains suspended by user instruction.

## Final diff and review status

The candidate diff was reviewed in an isolated Parent task branch. Parent Framework gitlink and MRTS are unchanged at this preparation stage. Task-branch publication and subsequent dependency-pin delivery are recorded separately. Product build, component tests, bounded host regression and documentation checks passed; official host qualification remains gated. No PR Quality Gate or master integration is asserted by this record.
