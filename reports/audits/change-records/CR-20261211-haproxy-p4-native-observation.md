# Change Record: CR-20261211-haproxy-p4-native-observation

**Language:** English | [Deutsch](CR-20261211-haproxy-p4-native-observation.de.md)

Native P4 observation and component validation checkpoint. Full host and H2 qualification remain open.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-haproxy-p4-native-observation |
| Date (UTC) | 2026-12-12 |
| Base revision | `bc5479ad3471c1eed388a5c48494310792780cab` |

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

The current component checkpoint integrates the H2 P4 producer with the H1/B9 source at the base revision above. The EOS fixture includes the separated native-bridge module and exercises EOS followed by OUTCOME and RELEASE, a sink failure after the first physical match row, and a sink failure while writing the separate host outcome. Assertions preserve sticky IO errors, abort cleanup, and absence of native-match replay.

The existing `make test-common-unit` target delegates to `common/tests/run-unit-tests.sh`. The integrated runner was executed on 2026-12-12 with:

```sh
rtk bypass env \
  MODSECURITY_INCLUDE_DIR='<prefix>/include' \
  MODSECURITY_LIB_DIR='<prefix>/lib' \
  OUTPUT_ROOT='<verified-run-root>' \
  MODE=all CC=gcc GITHUB_STEP_SUMMARY= \
  sh common/tests/run-unit-tests.sh
```

Result: exit 0, `common unit tests: PASS`, eight successful binary executions in plain mode and eight with ASan/UBSan. Each mode includes the existing capacity, authorization parser, Traefik decoder and HAProxy SPOP decoder tests, plus both P4 seams with the optional logged-rule-ID API enabled and disabled. The completed combined log is `h2-integrated-unit-all.log`; no separate empty-stderr claim is made. No source used by the final runner changed during execution.

The current native binding and production SPOP agent also built successfully with C17 and `-Wall -Wextra -Werror -Wconversion`, exit 0. The completed build log is `h2-integrated-production.log`. These build and component checks do not qualify the actual HTX host loop or the final native host source pair.

## Security impact

Native observation completeness cannot be inferred from missing optional API data. Observation rows preserve the distinction between native Allow and acknowledged host behavior. Neither an unobserved OUTCOME nor a matched benign rule can establish a healthy transport after an abort. Bounded snapshots and checked serializers limit metadata; mandatory sink errors remain terminal through cleanup.

## Runtime evidence

No full HAProxy host execution, H2 stream reset, neighboring-stream isolation or canonical admission PASS is claimed by this record. The SPOP EOS seam executes the actual owner task, binding observation getters, writer and Common JSONL serialization, while native EOS, RELEASE and abort operations are controlled seams. Its partial-match and host-outcome sink failures use real closed-reader pipes and EPIPE.

## Known limitations

The optional logged-rule-ID API can be unavailable or incomplete, producing an explicit incomplete observation. Logged matches do not establish which rule caused a disruptive intervention. Flushing a stream does not establish client transport or durable storage. Framework validation must correlate all observation rows with any later acknowledged host outcome.

## Remaining risks

Exact-source HTX and SPOP host builds, full host/client execution, H2 response and neighboring-stream effects, Framework validator admission, and the final Parent PR CI and SonarQubeCloud zero-new-issue gate remain required.

## Checks not run and rationale

Host and Framework qualification require the separately prepared source-bound runtime campaign. Current-source CI and SonarQubeCloud checks run through the PR after local validation. The current integrated plain and ASan/UBSan runner checks completed successfully; a separate current `sh -n` result is not claimed.

## Final diff and review status

Independent source review found no new concrete security finding in the H1/B9 integration. Test review identified the OUTCOME sink-failure gap, which is covered by the final fixture and passed in the integrated plain and ASan/UBSan runs. Source review and C seams establish component behavior only; the final combined diff, host qualification, Framework admission and PR delivery gates remain subject to main-agent review.
