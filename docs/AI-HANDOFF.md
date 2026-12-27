# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

Current maintenance (2026-12-27): RTK and Sonar integrations are removed from `rust` at the owner’s request. Earlier scanner and wrapper receipts below are historical evidence, not current requirements.

## Snapshot and goal

Snapshot **2026-11-28 UTC** (Claude Code). Goal: take over upstream
ModSecurity-nginx #410 (`satisfy any`), the #411 request-body post-handler
context check, and the open upstream PRs #421 (chunked/`Connection` headers
seen by the rules) and #423 (absolute `Location` seen by the rules) into the
Parent NGINX connector, and apply them to every other connector where the
same defect exists. Parent branch: `claude/nginx-upstream-sync-20261128`;
base `48c4672dc07458411288570515bb8357f1e9e581`. Delivery target: a Draft PR
from this branch on `Easton97-Jens/ModSecurity-conector`; read back its
current head and CI state before continuing. No merge is authorized.

The previous MRTS → Framework → Parent pin chain is complete: Parent #460
(`d21e34eb`) integrated Framework `b4d619127a3fbd2a4074998e874c592d693413b9`.
Its details remain in the
[2026-11-22 Change Record (historical)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/CR-20261122-reviewed-mrts-pin-chain.md).

## Relevant components and completed work

- `connectors/nginx/src/ngx_http_modsecurity_access.c`:
  `ngx_http_modsecurity_access_result()` finalizes access-phase interventions
  under `satisfy any`, keeps returning the status under `satisfy all`, and
  reports `NGX_OK` as `NGX_DECLINED`; `ngx_http_modsecurity_request_read()`
  handles a missing context.
- `connectors/nginx/src/ngx_http_modsecurity_header_filter.c`:
  `ngx_http_modsecurity_chunked_outcome()` (#421) and
  `ngx_http_modsecurity_location()` (#423).
- Provenance in `connectors/nginx/SOURCE_MAP.json` and the EN/DE origin map
  and README; facts, commands and runtime results in
  [CR-20261128-nginx-upstream-access-and-response-headers](../reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.md).

Cross-connector review: Apache (phase 1 in `post_read_request`, phase 2 in
`fixups`), HAProxy (HTX `http_reply_and_close()`, SPOE by operator rule
order), Envoy, Traefik and lighttpd have no equivalent defect, so no other
connector source changed.

## Changes selected for the PR

The two NGINX source files, `SOURCE_MAP.json`, the EN/DE origin map and
README, the EN/DE Change Record and this handoff pair. No Framework, MRTS,
gitlink, workflow or Common change.

## Decisions, rejected approaches and open work

- The `satisfy any` handling sits at the single handler exit instead of at
  the five upstream call sites, because the Parent handler funnels all
  results through `ngx_http_modsecurity_request_result()`.
- No Framework case was added: the scenarios need host-specific NGINX
  directives, the I12 path is frozen, and the compact default suite was not
  expanded. Run-private before/after checks are the evidence.
- 407 is normalized to 403 by the Common block-status table, and requests
  without `Host` are rejected by the Common request mapper; both are existing
  local policy, not changed here.
- Open: HTTP/3 runtime; a follow-up sync if upstream #421/#423 change before
  they merge; upstream #414/#416/#417 touch the same resolvers.

## Executed checks and limitations

| Scope | Result and boundary |
| --- | --- |
| `SECURITY_TOOLS_AUTO=0 rtk make check-nginx-c-standards` | passed (C17, C23, c2y with `-Wall -Wextra -Werror`) |
| NGINX 1.31.8 builds via `prepare-nginx-build.sh` | h1 and h1-h2, fix and `origin/master` baseline; pinned libModSecurity v3.0.17 and PCRE2 from the Codex cache |
| run-private H1 checks (39) | fix 35/39, baseline 20/39; the four deviations are the Common 407 and `Host` policies |
| run-private H2/TLS checks (8) | fix 8/8, baseline 4/8 |
| `rtk make check-nginx-common-adoption` | failed with the old pin `b4d6191` (pre-#423 collection contract); passes with Framework `3ee3ac86`, now pinned on `master` by #465 |

HTTP/3, sanitizers, Valgrind, specialist smokes and Framework cases were not
run. Raw results:
`$CODEX_RUN_ROOT/nginx-upstream-sync-20261128/` (local run root, not
committed).
Documentation and Change Record check results are in the Change Record.

## Repository-derived start, build and test commands

Use current `AGENTS.md`, routed policies, the root `Makefile` and the pinned
Framework. Relevant checks for this change: `make check-nginx-c-standards`,
`make check-bilingual-docs`, `make check-doc-links`,
`ci/tools/new-change-record.py check` and `git diff --check`.
Local NGINX builds use `modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh`
with a run-scoped `BUILD_ROOT` and `MSCONNECTOR_COMMON_SRC` set to `common/src`.

## Next steps

1. Done: Framework #189 merged (`3ee3ac86`); the gitlink was updated on
   Parent `master` by #465 (`update-submodules.yml`, merged as `0c2698a2`),
   because the local pre-commit hook admits a staged gitlink only with an
   operator-owned admission. Follow-up for SonarCloud `c:S1659`: Framework
   #195 (`987cd754`) and Parent pin #466 (`252991a5`) merged; both
   declarations are split in this branch. At that time, the local Sonar
   integration was suspended at the user's direction (scanner: "Pending
   workspace limit reached"); commits and pushes ran without the local Sonar
   hook while PR CI secret scanning and SonarCloud stayed in force.
2. Read back the Draft PR head, CI checks and reviews
   for this branch; remediate only task-owned findings with follow-up commits.
3. If upstream #421 or #423 change before merging, compare their final heads
   with `connectors/nginx/SOURCE_MAP.json` and sync again.
4. Optional: HTTP/3 runtime check with the `h1-h2-h3-quic` profile.
