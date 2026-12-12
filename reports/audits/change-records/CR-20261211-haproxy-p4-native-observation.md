# Change Record: CR-20261211-haproxy-p4-native-observation

**Language:** English | [Deutsch](CR-20261211-haproxy-p4-native-observation.de.md)

Native P4 observation with component validation and bounded native H2 profile qualification. Full active acceptance and PR delivery remain open.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-haproxy-p4-native-observation |
| Date (UTC) | 2026-12-11 |
| Base revision | `fc9572c8c7f8ad33b2d09c8fd903062a4dfad333` |

## Motivation and problem statement

A healthy native P4 Allow can contain logged rule matches without an intervention. The native owner needs a complete, bounded observation of those matches for the same transaction. The usual SPOP response-companion path ends with EOS followed by RELEASE and does not send OUTCOME; attaching match emission only to OUTCOME loses that path. Native match observations also must not manufacture a healthy host action after an actual abort.

## Acceptance criteria

Emit ordered new P4 match observations and an explicit completion record, including zero matches. Preserve incomplete native observations as incomplete. Emit observations at healthy SPOP EOS before RELEASE without requiring OUTCOME. Keep later acknowledged host outcomes separate, preserve contradictory or aborted observations, and retain mandatory sink failures through owner cleanup. Run the new Parent regression seams through the existing Common unit runner with both optional API variants.

## Implementation decision and rationale

The binding captures bounded native logged-rule-ID snapshots before P4 input and after successful P4 completion. Only a consistent prefix and complete native API read admit new `rule_match` rows followed by `phase_complete` with reason `native_phase4_matches_complete`. Missing or inconsistent optional API data emits `observation_incomplete`. Logged IDs remain observation metadata and do not identify a causally disruptive rule.

The native HTX path consumes this observation API. The SPOP owner writes native observations after healthy Allow-EOS before normal RELEASE. Before an acknowledged OUTCOME, actual action stays empty, visible status is zero and transport is `not_observable`. A later validated OUTCOME creates a separate `host_outcome` row and retains the actual host action, abort state and transport consistency. Event sink failures remain sticky; release after a mandatory write failure consumes the owner through abort cleanup.

## Changed files

HAProxy native binding and header, HTX filter, split SPOP native bridge, two Parent C regression seams, Common unit runner, and paired HAProxy connector/source documentation. Reusable admission validators and host evidence remain Framework responsibilities. This change contains no Framework gitlink or revision-pin update.

## Commands executed

The implementation worker reported successful strict C17 builds with `-Wall -Wextra -Werror -Wconversion` and execution of both Binding and real SPOP EOS-task seams, with the optional native logged-rule-ID API enabled and disabled. Split SPOP syntax compilation also passed. The main agent separately reviewed the source and retained the exact task-local command outputs.

The existing `make test-common-unit` target delegates to `common/tests/run-unit-tests.sh`. The integrated runner was executed with:

```sh
rtk bypass env \
  MODSECURITY_INCLUDE_DIR='<prefix>/include' \
  MODSECURITY_LIB_DIR='<prefix>/lib' \
  OUTPUT_ROOT='<verified-run-root>' \
  MODE=all CC=gcc GITHUB_STEP_SUMMARY= \
  sh common/tests/run-unit-tests.sh
```

Result: exit 0, `common unit tests: PASS`, eight successful binary executions in plain mode and eight with ASan/UBSan. Each mode includes the existing capacity, authorization parser, Traefik decoder and HAProxy SPOP decoder tests, plus both P4 seams with the optional logged-rule-ID API enabled and disabled. The checked final log has distinct API-variant summary labels and empty stderr. Raw outputs remain in `<verified-run-root>/h2-integrated-unit-all-final.stdout.log` and the paired stderr log. `sh -n common/tests/run-unit-tests.sh` also passed. No source used by the final runner changed during execution.

## Security impact

Native observation completeness cannot be inferred from missing optional API data. Observation rows preserve the distinction between native Allow and acknowledged host behavior. Neither an unobserved OUTCOME nor a matched benign rule can establish a healthy transport after an abort. Bounded snapshots and checked serializers limit metadata; mandatory sink errors remain terminal through cleanup.

## Runtime evidence

The SPOP EOS seam executes the actual owner task, binding observation getters, writer and Common JSONL serialization, while native EOS, RELEASE and abort operations are controlled seams. Its sink failure uses a real closed-reader pipe and EPIPE. These C seams establish component behavior.

The prepared HTX/SPOP builds passed at Parent `d8b629e135d8090ce4130b61bbf05a7a8f6e3162`
and Framework `15dfb99ed7bb8294e4bf2872b7e7da8b288de61a`.
`h2-htx-dec12-06` and `h2-spop-dec11-04` each passed twelve native profile cases
and separate bundle revalidation with `complete_profile=true`, `evaluated=12`
and no case-level `NOT_EXECUTED`. Portable task references are
`chat05-continuation-20261211/h2-htx-runtime-06/report.json`,
`chat05-continuation-20261211/h2-spop-runtime-04/report.json` and the matching
`h2-htx-runtime-06.bundle-validate.stdout.log` and
`h2-spop-runtime-04.bundle-validate.stdout.log` under the same task root.

- HTX receipt: `02f62d7984cc63735648ea976a31860e550cc8489a8e93c967700c5ae88feb52`
- SPOP receipt: `86a45865ce5c96e7a682d3cdbb15712c5c6486ec8c80ed18dd6bb63b2af65ef4`

Post-merge Framework regression validation passed 71/71 H1 tests and 65/65 H2 tests.

These receipts qualify only the recorded tested source pair, Framework `15dfb99ed7bb8294e4bf2872b7e7da8b288de61a` and Parent `d8b629e135d8090ce4130b61bbf05a7a8f6e3162`. Every later PR head requires its own host qualification and delivery gates. `catalog_promotion` remains
`not_performed`; the SPOP report records `full_acceptance_campaign=NOT_RUN`.
The historical 51 cases and full active matrix remain open. The dedicated Parent Framework gitlink/pin update and the dependent Parent PR gates remain pending.

## Known limitations

The optional logged-rule-ID API can be unavailable or incomplete, producing an explicit incomplete observation. Logged matches do not establish which rule caused a disruptive intervention. Flushing a stream does not establish client transport or durable storage. Framework validation must correlate all observation rows with any later acknowledged host outcome.

## Remaining risks

The exact-source HTX/SPOP builds, both twelve-case native H2 profile campaigns and separate Framework bundle admissions passed for the recorded source pair. The final Parent PR CI, SonarQubeCloud zero-new-issue gate, full active campaign and qualification of any later source revision remain required.

## Checks not run and rationale

The separately prepared source-bound host campaigns and Framework bundle checks completed successfully for the pair above. CI and SonarQubeCloud for the final source revision run through the PR after local validation. Full active acceptance, delivery gates and any later final-source rerun remain open. The integrated plain and ASan/UBSan runner checks completed successfully.

## Final diff and review status

Independent source review found no new concrete finding after the EOS correction. The integrated plain and ASan/UBSan runner checks passed. Source review and C seams establish component behavior; the separate native campaigns and bundle admissions qualify their recorded source pair. The final combined diff, final-source qualification and PR delivery gates remain subject to main-agent review.
