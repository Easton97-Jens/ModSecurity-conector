# Change Record: CR-20261129-lighttpd-h1-strict-abort

**Language:** English | [Deutsch](CR-20261129-lighttpd-h1-strict-abort.de.md)



## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-lighttpd-h1-strict-abort |
| Date (UTC) | 2026-11-29 |
| Base revision | `6e4b4791e84070e3c4b44bee4a6161450387b46f` |

## Motivation and problem statement

The former patched post-commit Strict branch continued without executing a client abort. The selected H1 path needs a real transport action after the response has committed.

## Acceptance criteria

Build and load the matching patched host/module; preserve precommit denial; after a synchronized committed prefix, Strict must produce an incomplete response and a healthy follow-up. Safe must preserve delivery with a truthful host event. Full canonical Stock and patched qualification remains open.

## Implementation decision and rationale

The capability manifest describes the affected H1/P4 source mechanisms as `implemented_not_asserted`, with historical bounded diagnostics and pending canonical qualification stated explicitly. It does not mark them supported or verified.

Add `http_chunk_msconnector_abort_response()` to discard unsent output while preserving sent counters and entering native backend-error cleanup. Detect header commit using `bytes_out > 0`, record `abort_connection`, and avoid reset commit-state synchronization after finished P4. Require `response_body_mode=streaming` for Strict. The new export requires rebuilding host and module together; ABI structure layout remains v2.

## Changed files

- `connectors/lighttpd/patches/0001-lighttpd-msconnector-stream-hooks.patch`
- `connectors/lighttpd/module/mod_msconnector.c`
- `connectors/profile_registry.c`
- `connectors/lighttpd/capabilities.json`
- `connectors/lighttpd/build/build_patched_core.sh`
- `connectors/lighttpd/build/build_patched_host.sh`
- `connectors/lighttpd/README.md`
- `connectors/lighttpd/README.de.md`
- `docs/connectors/lighttpd.md`
- `docs/connectors/lighttpd.de.md`

This EN/DE Change Record pair records the change. No generated evidence was edited.

## Commands executed

Current-base preparation repeated the C17/-Werror Stock build, patch dry-run/application, fresh patched core/module build, exact-pinned Framework host configuration check, bilingual/path/link checks and Change Record structure check successfully. The native metadata drift check passed. The initial capability check rejected the newly accurate implemented_not_asserted states because its Framework host-model table still required not_implemented; the updated separate Framework candidate subsequently passed the native capability check (six connectors, 60 capabilities). The Parent pin is unchanged at this preparation stage. govulncheck provisioning again reported its existing module checksum mismatch; no security-tool pass is claimed.

The candidate was transplanted from its original `0c2698a2f75993510be85403827524f3d1958b77` base onto the current delivery base above. The newer master commits do not overlap these changed paths. The Framework pin remains `987cd75434a7fd46d18b5140cc35e45ec36a57c7` until separate Framework delivery. Historical runtime receipts below retain their original source composition and do not qualify this new base.

`make -C connectors/lighttpd check-lighttpd-core-patch check-lighttpd-patched-host` passed with explicit Framework, source, SDK and Candidate3/Candidate4 build roots. Patch application, native host/module build and configuration checks passed. A task-local Python H1 diagnostic ran under `www-data`. The Change Record scaffold was created with `ci/tools/new-change-record.py`; archive structure check and `git diff --check` passed. `make check-bilingual-docs check-doc-links` passed with the exact pinned Framework submodule materialized in the isolated clone.

## Security impact

Strict H1 stops queued response data after a late rule denial. This cannot retract bytes already delivered. Native Reject and technical/API/audit error handling remain separate. No privileges, authentication, namespace controls or validation gates were changed. The user explicitly authorized continuing without the blocked Sonar hook for this task; no new Secrets pass is claimed.

## Runtime evidence

Fresh bounded diagnostics on delivery base 6e4b4791 with dirty candidate source and Framework 987cd754 repeated the genuine Stock host plus freshly built Sidecar under UID/GID 33: both modes passed P1–P3 403, P4 200 with 15/15 bytes, and follow-up 200/20; Safe logged log_only and Strict abort_connection. The fresh patched host/module repeated Safe 49/49, Strict 21/49 then EOF, prefix before tail, native Reject 65535/65537 in both modes, and follow-up 200/28. Same-context native preflights passed; cleanup stopped all task hosts and removed the Stock spool. Receipts retain source/binary hashes under external run lighttpd-delivery-20261129/parent-agent. These are bounded diagnostics with canonical_qualification=false and no Stock operator attestation.

Bounded synthetic loopback H1 diagnostic, not canonical qualification: Candidate3 returned P1–P3 and compact P4 denial `403`, allowed/follow-up `200`; late Safe `200` with 49/49 declared bytes, late Strict `200` with 21/49 bytes then EOF. The prefix reached the client before release of the upstream tail. Candidate3 Strict events recorded rule `1100301`, `abort_connection`, and 49 inspected bytes; its host log no longer contained `phase_sequence`. Candidate2 Safe events recorded `log_only`. Early upstream EOF separately returned 21/49 bytes with `upstream_disconnect`. Direct Stock-sidecar diagnostics observed complete fixed-CL delivery in Safe and Strict. A separate bounded diagnostic with the genuine Stock Lighttpd 1.4.85 host and fresh Sidecar under UID/GID 33 observed P1–P3 denial (403), P4 Safe and Strict 200 with 15/15 declared bytes then EOF, and a healthy 200 follow-up. The backend access log contains only the P3, P4, and follow-up requests. The Strict P4 host event was `abort_connection`, while Safe recorded `log_only`. This run is explicitly not the operator-attested canonical qualification.

Candidate4 build and host checks also passed. Its bounded synchronized H1 limit case used explicit `SecResponseBodyLimit 65536` and `SecResponseBodyLimitAction Reject`: both Safe and Strict returned the committed `200` prefix, stopped after 65535/65537 declared bytes with EOF, and served a healthy `200` follow-up. The client prefix preceded release of the upstream tail. Correlated engine `body_limit` deny and host `body_limit` `abort_connection` events recorded `connection_aborted=true`. No `phase_sequence` error appeared. The module now applies the same H1 stop to committed native Reject in every mode rather than invoking the uncommitted denial path. This remains synthetic diagnostic evidence.

## Known limitations

HTTP/2, gzip/br, unexamined file/zero-copy paths and short-write fault injection lack qualification. Stock fixed-CL Strict may deliver all declared bytes before its EOS shutdown. The canonical patched Framework lifecycle still requires admitted execution. The official Stock real-host runner requires an independent operator artifact attestation; the bounded genuine-host diagnostic does not satisfy that gate.

## Remaining risks

A bounded native diagnostic does not establish all host/protocol behavior. The local libmodsecurity merge of `SecResponseBodyMimeTypesClear` followed by `SecResponseBodyMimeType text/plain` in one load discarded the MIME selection; the diagnostic omitted Clear and verified P4 execution. Effective MIME and limit configuration must be checked for future runs.

## Checks not run and rationale

Full canonical lifecycle did not produce a test result before the 220-second timeout during SDK provisioning. The Stock host and Sidecar passed same-context native preflight under UID/GID 33. Independent operator attestation for the official Stock runner remains outstanding; the patched canonical namespace launcher also remains unadmitted. Hosted CI, current-head Sonar Quality Gate and delivery checks have not run; no PR exists for this change.

## Final diff and review status

The candidate diff was reviewed in an isolated Parent task branch; static review found no concrete introduced defect in the H1 helper/reset path. Task-branch publication and subsequent dependency-pin delivery are recorded separately. No canonical acceptance, PR Quality Gate or master integration is asserted by this record.
