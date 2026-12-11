# Change Record: CR-20261211-native-sonar-error-code-labels

**Language:** English | [Deutsch](CR-20261211-native-sonar-error-code-labels.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-native-sonar-error-code-labels |
| Date (UTC) | 2026-12-11 |
| Base revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation and problem statement

The Native target SonarQube Cloud workflow on the base revision fails its Traefik Engine, Traefik forwardAuth and three Envoy project gates. Each project reports three new-code `csecurity:S5145` paths from trusted authorization callbacks to the classified error log. Source review found no arbitrary callback bytes at that sink: the source label is allowlisted, the error name comes from a static literal table, and request/transaction data is not printed. The table lookup crosses a translation-unit boundary that the analyzer may not recognize as a closed literal mapping.

## Acceptance criteria

- `msconnector_error_code_name()` returns the same fixed label for each existing error code and `internal` for an unknown code.
- The authorization log remains one bounded classification line for a hostile callback source; the existing real-callback regression and legitimate Common behavior pass.
- The focused C17 warnings-as-errors check and Common unit suite pass. Current-head CI and all five affected Native SonarCloud project gates must be read back before a quality claim.

## Implementation decision and rationale

Replace only the name lookup in `common/src/error.c` with a closed `switch` whose return expressions are string literals. Keep the existing description table for `msconnector_error_default_message()` and leave status, source allowlist, configuration and log format unchanged. This makes the literal-only boundary visible at the public function without adding a suppression or changing a Quality Gate. Table-to-switch parity was checked for all 21 existing code/name pairs and the `internal` fallback.

## Changed files

- `common/src/error.c`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.md`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.de.md`

## Commands executed

- Manual `analyze secrets --stdin` through `rtk bypass /usr/local/bin/sonar-with-env`: exit 0 for the changed source and this record pair after editing.
- `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Wconversion -Icommon/include -fsyntax-only common/src/error.c`: exit 0.
- `rtk bypass env ... make test-common-unit` with an external libModSecurity 3.0.17 include/library cache and external `OUTPUT_ROOT`: exit 0. Plain and ASan/UBSan runs each passed response-companion capacity, authorization request, Traefik engine protocol and HAProxy SPOP decoder tests.
- `rtk bypass git diff --check`: exit 0 after this record pair was filled; staged-diff check exited 0.
- `rtk bypass env FRAMEWORK_ROOT=<parent-worktree>/modules/ModSecurity-test-Framework ... make check-bilingual-docs` and `make check-doc-links`: each exit 0 with pinned Framework `02db2e5f`.
- `rtk bypass env ... python3 ci/tools/new-change-record.py check`: exit 0 (structure only). Framework Change Record contract regression: 4/4 PASS. An older Parent `tests.*` unittest invocation from the traceability document failed at import because those modules do not exist in this checkout; the current Framework contract regression then passed.
- Read-only Sonar CLI Quality Gate queries for the five affected explicit Native project keys on base `master`: each returned ERROR on `new_security_rating` (B) with three S5145 paths. These are base findings, not a result for the new source.

## Security impact

The inspected error log prints only fixed connector/profile classifications, the allowlisted source label and the error-code name. A hostile callback CR/LF source was already mapped to `unknown`; no validated log-injection vulnerability was established for the three reported paths. The change preserves this invariant and makes the error name's fixed-literal mapping explicit. It does not weaken redaction or permit request identifiers, headers, bodies or transaction bytes in the diagnostic line.

## Runtime evidence

The Common unit test invokes the real authorization completion callback and checks a single safe stderr line and unchanged HTTP error status. It is a unit/integration boundary test, not a new Traefik or Envoy host, client-wire, CRS or H2 receipt.

## Known limitations

The reused external SDK cache was sufficient for local compilation and unit execution, but this run did not independently rebuild libModSecurity from the current revision. SonarCloud's CFamily analyzer and current PR Quality Gate have not yet assessed this change. A direct host runtime retake is separate Chat 07 work.

## Remaining risks

The analyzer may continue reporting one or more callback paths despite the explicit switch. In that case the current-head flow and actual sink must be rechecked without suppressing a rule or declaring a false positive by shortcut. The Parent `master` Native target workflow remains failed until a separately verified change is integrated.

## Checks not run and rationale

No current-head PR/CI/SonarCloud run exists yet; delivery and its independent gates remain pending. A fresh Traefik/Envoy host runtime run is outside this focused log-classification source clarification and is tracked under Chat 07 separately.

## Final diff and review status

Source diff and static table/switch parity were reviewed locally. Documentation and local diff checks passed; staged-diff check passed; PR review, current-head CI and merge are pending; this record makes no merge or full Chat 07 completion claim.
