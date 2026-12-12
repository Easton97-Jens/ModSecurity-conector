# Change Record: CR-20261211-haproxy-spop-h1-terminal-p2

**Language:** English | [Deutsch](CR-20261211-haproxy-spop-h1-terminal-p2.de.md)

Parent source and component validation checkpoint. Fresh host qualification and delivery gates remain open.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-haproxy-spop-h1-terminal-p2 |
| Date (UTC) | 2026-12-11 |
| Base revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation and problem statement

The response companion must distinguish a native response-body Reject from a technical connector failure and preserve a clean terminal intervention through the SPOP owner bridge. A successful request also needs a native P2 snapshot before its transaction handle is handed to the response companion, so admission can verify actual body completion and inspected length for the same transaction.

## Acceptance criteria

Preserve native response Reject through a closed typed result; require MRC1 v3 on all peers; stop HAProxy output for Reject in every mode; retain technical RELEASE/close failures; reject contradictory native metadata; emit source-owned P2 status, EOS, seen/inspected byte counts and truncation in the existing decision row. Fresh host and client evidence is required before canonical runtime acceptance.

## Implementation decision and rationale

RESULT payload byte 3 bit 0 carries a successful native response-body Reject only on RESPONSE_EOS or OUTCOME, with DENY/403, no protocol error and empty rule/redirect fields. Unknown or contradictory fields fail closed. The native SPOP owner bridge propagates the body-limit type and accepts Reject only for the native response-body phase with Deny403, action deny, BODY_LIMIT error class and no redirect or rule. Exact v3 matching rejects older peers before an untyped decision can be misclassified. HAProxy logs a clean Strict/Reject action only after successful terminal cleanup; technical failures remain errors. Envoy/Traefik Go peers use v3 and reject unsupported typed results as protocol errors.

The native P2 producer captures `status`, `eos_seen`, `body_bytes_seen`, `body_bytes_inspected` and `body_truncated` in the existing atomic SPOP decision row before handle handoff. Inspected bytes use the retained native body length after successful P2. ProcessPartial can remain Allow with a shorter inspected prefix and truncation; that is distinguishable from complete-body inspection.

## Changed files

Common protocol/client/transport sources under `common/runtime/`; HAProxy HTX overlay, native binding and split SPOP runtime owner bridge, decision log and production handler; Envoy and Traefik Go response-observer peers. Updated EN/DE documentation pairs cover the transaction-phase contract and these connector protocols. Reusable regression fixtures, schemas and canonical admission belong to the separate Framework repository. The Parent Framework gitlink and revision pins are excluded from this source change.

## Commands executed

The main agent reported these checks against the isolated candidates, with task artifacts below `/var/tmp/codex/ModSecurity-conector/runs/chat05-continuation-20261211/` and the existing explicit libModSecurity include/library prefix:

- `rtk bypass make -C connectors/haproxy build-spoa-runtime BUILD_ROOT=<task>/build MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib`: exit 0 after the final BODY_LIMIT guard correction; C17 production SPOP build and optional Rule-ID probe succeeded.
- `rtk bypass env MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib OUTPUT_ROOT=<task>/unit-output MODE=plain make test-common-unit`: exit 0; capacity, 31 authorization parser, 60 Traefik decoder and 77 HAProxy decoder cases passed. This run preceded the final owner-bridge guard correction; the subsequent native owner conversion test and SPOP build cover that correction.
- With explicit Parent/Framework roots, revision, Python import paths, external cache and short external TMPDIR, Framework Python 3.15.2 `-P -m unittest -q` ran the four `test_haproxy_spop_h1_{observer,admission,dispatch,retention}` modules: exit 0, 68 tests passed.
- The same selected interpreter ran `-P -m unittest -q connector_suite.modsecurity_connector_tests.test_haproxy_htx_filter_security_contract connector_suite.modsecurity_connector_tests.test_haproxy_native_companion_events` with the H1 on-demand profile and explicit native dependency paths: exit 0, 19 tests passed, including actual owner conversion and native P2 observations.
- Framework `response_companion_client_test.c` and `response_companion_transport_test.c` were compiled against the Parent Common sources with GCC C17, `-O2 -Wall -Wextra -Werror -Wconversion -pthread` and executed from external task storage: both exit 0. A bounded integer conversion in the transport test was corrected before the successful build.
- `rtk bypass ... ci/tools/new-change-record.py create --name haproxy-spop-h1-terminal-p2 --date 2026-12-11 --base-revision 958c99a0c6641ec3e9e368204eab5083d2873b91`: exit 0 with the configured Framework interpreter and explicit import context; created this paired record scaffold.

These are component/build results. Framework-owned test changes and their final revision are recorded separately.

## Security impact

Response size or content can trigger native limits. The private MRC1 boundary preserves their type and rejects unknown flags, inconsistent status/operation/text and old protocol versions. The native owner bridge validates the originating BODY_LIMIT decision rather than inferring Reject from status alone. P2 metadata is native transaction state and does not prove forwarding or buffering behavior. A requested stream abort does not manufacture an observed client transport result. Technical terminal cleanup failures remain visible.

## Runtime evidence

No fresh native HAProxy host acceptance or canonical PASS is claimed by this record. The focused tests exercise compiled components and native event production. Source-bound Strict/Reject host behavior, raw client response, legitimate follow-up, cleanup and retained-original evidence remain required for the final committed Parent/Framework pair.

## Known limitations

MRC1 v3 requires coordinated observer/listener upgrades; v1/v2 peers fail closed. Envoy/Traefik Go response observers reject typed native response Reject and are not qualified here for a clean Reject host outcome. ProcessPartial inspection is explicitly partial. Already forwarded bytes cannot be recalled.

## Remaining risks

The current native H1 host run and canonical original/retained admission are outstanding. H2 P4 qualification and the historical SPOP multi-case diagnosis remain separate unfinished work. A successful component test does not prove downstream truncation, stream isolation or the regular multi-case runner. Current-source CI and SonarQubeCloud results are required before delivery approval.

## Checks not run and rationale

Fresh native host/client qualification, canonical promotion, full repository documentation/link gates, final-source PR CI and SonarQubeCloud zero-new-issue checks have not yet been completed at this checkpoint. They are the next source-bound validation and delivery milestones. No PR number or merge result is assigned here.

## Final diff and review status

The previous local December 3 record was removed from this candidate. Independent source review found no remaining concrete defect after the native BODY_LIMIT guard correction. The staged diff whitespace check and focused EN/DE pair checks passed. This record covers component evidence; current-source native host proof, PR CI, SonarQubeCloud and delivery gates are tracked separately. No raw logs, payloads, credentials or sensitive environment values are recorded.
