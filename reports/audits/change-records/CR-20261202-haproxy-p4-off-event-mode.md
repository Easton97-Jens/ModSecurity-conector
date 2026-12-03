# Change Record: CR-20261202-haproxy-p4-off-event-mode

**Language:** English | [Deutsch](CR-20261202-haproxy-p4-off-event-mode.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-haproxy-p4-off-event-mode |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

A fresh native HAProxy H1 response-body probe on Parent `d056959c` and Framework `15fa99cb` configured the effective HTX filter with `phase4-mode off`. The client received the full 44-byte response and a successful follow-up, but the original native decision event labeled `late_intervention_mode` as `safe`. The original-evidence validator correctly failed the Off case and the complete run. The filter collapsed every non-Strict value to `safe` when filling this event field.

## Acceptance criteria

The direct HTX decision event reports the exact effective Off, Safe, or Strict filter mode. The existing original-evidence Off probe accepts the new Parent build while still binding effective config, native event, client bytes, terminal state, and follow-up. Strict, Reject, high-limit, and MIME-excluded controls remain valid; no unrelated profile or gate changes.

## Implementation decision and rationale

Map the three declared phase-4 modes explicitly when preparing the native direct event. Leave an unset or unknown mode unlabeled instead of claiming Safe. This changes event metadata only; the response and transport decisions remain in their existing branches.

## Changed files

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/haproxy/README.md` and `README.de.md`
- This Change Record and its German companion

## Commands executed

The failing native host run and separate reopening of all five original receipts were completed before the source change. `make check-haproxy-common-adoption`, `make check-haproxy-c-standard-wiring`, `make check-bilingual-docs`, and `git diff --check` passed on this Parent candidate with the explicit Framework root. `make check-doc-links` is tracked separately. Native compile and host retest are not yet claimed by this record.

## Security impact

Incorrect metadata could lead a consumer to treat an Off configuration as Safe. The patch restores truthful mode reporting without weakening rule enforcement, audit failures, isolation, redaction, or CI gates.

## Runtime evidence

Before the fix, Off produced client 200/full 44 bytes/EOS and a follow-up 200/24 bytes/EOS with effective `phase4-mode off`, yet the native P4 event reported `safe`; the original-file CLI validator failed this contradiction. Four other P4 probes passed. The old run and independent cleanup are retained under `runs/chat05-htx-h1-p4-hardened-host-20261202`. A fresh host result for this Parent commit is pending.

## Known limitations

This change corrects the native direct event label. It does not establish a canonical SPOP P1–P4 lifecycle or H2 Off/Reject result.

## Remaining risks

The final Parent SHA still needs native compile, independent review, exact-pair host rerun, current-head CI and SonarQubeCloud if delivered by PR.

## Checks not run and rationale

The complete active suite and local manual Sonar scan are not claimed. The user expressly waived the latter for this implementation; Cloud gates remain required for delivery.

## Final diff and review status

The diff is restricted to the HAProxy HTX event label and companion documentation. An independent focused security review found no material weakening; native compile and host retest remain pending.

## Master integration preparation, 2026-12-03

The PR branch was merged forward with Parent master `7c498c19b16e280bb7973491a25339b2e3f56f49` without rewriting published history. Git resolved the merge without conflicts. The final product diff against that master remains this event-label fix, the HAProxy EN/DE README pair and this Change Record pair; the current master SPDX header is preserved. The Framework gitlink is the unchanged master pin `3d7ac0666e924a1cb36118b3efa6a1e93e48c3be`.

Repository-native `check-haproxy-common-adoption`, `check-haproxy-c-standard-wiring`, `check-haproxy-htx-overlay`, `check-bilingual-docs`, `check-doc-links` and `git diff --check` were rerun with the explicit pinned Framework path. These checks cover source wiring and documentation; a new runtime result is not claimed for the merged Parent head. Current-head CI, SonarQubeCloud Quality Gate and zero new open issues remain required before merging PR #488.

The preparation was updated again after Parent master advanced to `5e2199dc84c2848bf05251307acdb6b2c4b9a441` through pin PR #497. This second forward merge is conflict-free and accepts its Framework pin `5e2dfc171db9b382b40ca764aff9ff19c7bcd256`, workflow action projections and project-version lock. The five-file product diff is preserved; local source, documentation and pin checks use this exact new Framework checkout. No new native runtime result is claimed.
