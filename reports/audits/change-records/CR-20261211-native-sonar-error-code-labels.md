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

The full archived runner regression also exposed two Make input paths: Traefik caller variables were frozen only after the revision query had already constructed a shell environment, and interpreter values were inserted directly into Traefik and root test recipes. Caller text containing Make functions or shell syntax could therefore be evaluated. This record includes the focused repair needed to complete that regression.

## Acceptance criteria

- `msconnector_error_code_name()` returns the same fixed label for each existing error code and `internal` for an unknown code.
- The authorization log remains one bounded classification line for a hostile callback source; the existing real-callback regression and legitimate Common behavior pass.
- Caller-supplied Traefik variables remain literal before the first shell query; interpreter paths remain one executable argument in Traefik and root Framework test recipes. All 14 archived selected-runner tests pass with their hostile-input assertions retained.
- The focused C17 warnings-as-errors check and Common unit suite pass. Current-head CI and all five affected Native SonarCloud project gates must be read back before a quality claim.

## Implementation decision and rationale

Replace only the name lookup in `common/src/error.c` with a closed `switch` whose return expressions are string literals. Keep the existing description table for `msconnector_error_default_message()` and leave status, source allowlist, configuration and log format unchanged. This makes the literal-only boundary visible at the public function without adding a suppression or changing a Quality Gate. Table-to-switch parity was checked for all 21 existing code/name pairs and the `internal` fallback.

Traefik now freezes `PYTHON`, `TRAEFIK_BIN` and both socket-parent variables before its first `$(shell)` call. The public `ACTIVE_TEST_RUNNER` declaration retains the exact Framework delegation signature. Each of its four calling targets uses a private override that invokes the literal exported interpreter through quoted shell environment expansion. This preserves the pinned architecture check while leaving `PYTHON` unchanged for prerequisites, subsequent scripts and recursive Make calls. The override also prevents callers from replacing those Framework runner commands. The root Makefile freezes caller-provided `PYTHON` before the revision query and snapshots the resolved interpreter in exported `PYTHON_EXEC`. A target-private override expands `PYTHON` to the quoted shell environment reference for the native and Go Framework test entrypoints. This keeps the interpreter path as one executable argument while retaining the exact delegation recipe expected by the pinned Framework checker; the private override does not reach prerequisites. Repository-owned interpreter defaults remain evaluable.

## Changed files

- `common/src/error.c`
- `Makefile`
- `connectors/traefik/Makefile`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.md`
- `reports/audits/change-records/CR-20261211-native-sonar-error-code-labels.de.md`

## Commands executed

- Manual `analyze secrets --stdin` through `rtk bypass /usr/local/bin/sonar-with-env`: exit 0 for the changed source and this record pair after editing.
- `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Wconversion -Icommon/include -fsyntax-only common/src/error.c`: exit 0.
- `rtk bypass env ... make test-common-unit` with an external libModSecurity 3.0.17 include/library cache and external `OUTPUT_ROOT`: exit 0. Plain and ASan/UBSan runs each passed response-companion capacity, authorization request, Traefik engine protocol and HAProxy SPOP decoder tests.
- After the root recipe compatibility change, `rtk bypass git diff --check` exited 0 on the current local edits. The earlier staged-diff check also exited 0; a staged check for the final commit remains pending.
- After the root recipe compatibility change, the Parent bilingual documentation and link checks, plus `ci/tools/new-change-record.py check`, each exited 0 on the current local edits. Task run `t07-resume-20261211` retains the logs under `final-local-current/`.
- `rtk bypass env ... python3 ci/tools/new-change-record.py check`: exit 0 (structure only). Framework Change Record contract regression: 4/4 PASS. An older Parent `tests.*` unittest invocation from the traceability document failed at import because those modules do not exist in this checkout; the current Framework contract regression then passed.
- Read-only Sonar CLI Quality Gate queries for the five affected explicit Native project keys on base `master` revision `958c99a0c6641ec3e9e368204eab5083d2873b91`: each returned ERROR on `new_security_rating` (B) with three S5145 paths. These are base findings, not a result for the new source.

- Full archived `test_no_crs_selected_runner_wiring` module with exact Python 3.15.2, explicit Parent/Framework roots, `TEST_ROOT`, `PYTHONPATH` and `ON_DEMAND_TESTS=1`: exit 0, 13/13 tests passed after the Make repairs. Task run `t07-resume-20261211`, artifact-relative log `framework-tests/selected-runner-after-root-make-fix.log`; matching `.exit.json` records the invocation and revision identities. Both worktrees contained the described local edits; this is not yet a final-commit retest.
- After the root recipe compatibility change, the pinned remaining-connectors build-wiring checker exited 0 (`parent-tests/checker-compatible/checker.log`). The full archived `test_no_crs_selected_runner_wiring` module passed 14/14 tests, exit 0 (`framework-tests/root-recipe/selected-full.log`), including both root native and Go recipe regressions. These results cover the current local edits and do not replace final-commit CI or host evidence.
- PR head `00e13a753fc89c15dd911d7bfef3bfaff3850259` exposed a shared architecture-check failure in Lint, Common and NGINX: the quoted Traefik runner declaration did not match the pinned public runner signature. Those historical CI runs remain failed. After the scoped runner correction, the main agent observed Exit 0 for the pinned architecture checker, all 14 archived selected-runner tests, Parent bilingual documentation and links, and the Change Record checker. Task run `t07-resume-20261211` retains `parent-architecture-fix/architecture.log`, `parent-architecture-fix/selected-runner.log`, `parent-architecture-fix/parent-documentation.log` and `parent-architecture-fix/parent-record.log`.
- The main agent also invoked the actual Traefik `test-engine-service` runner with a hostile interpreter pathname: Exit 0, exact NUL-delimited arguments, no injection marker, and a caller-supplied runner override rejected. Evidence is `parent-architecture-fix/actual-traefik-runner/probe.exit.json` and `parent-architecture-fix/actual-traefik-runner/probe.log` within the same task run. These checks cover local edits; final-head CI, SonarCloud and host acceptance remain pending.
- PR #516 head `149e9a6de88723594632e46566e46d94e4f07c34` had 20/20 successful PR workflows and Quality Gate OK with 0 new OPEN/CONFIRMED issues and 0 hotspots in the Parent main project and all five affected Native projects. Those results predate the Make edits and do not certify the final head.

## Security impact

The inspected error log prints only fixed connector/profile classifications, the allowlisted source label and the error-code name. A hostile callback CR/LF source was already mapped to `unknown`; no validated log-injection vulnerability was established for the three reported paths. The change preserves this invariant and makes the error name's fixed-literal mapping explicit. It does not weaken redaction or permit request identifiers, headers, bodies or transaction bytes in the diagnostic line.

The Make repair addresses caller-controlled build inputs, not an observed remote request path. It prevents early Make-function evaluation and shell interpretation of interpreter values while preserving the hostile-input tests.

## Runtime evidence

The Common unit test invokes the real authorization completion callback and checks a single safe stderr line and unchanged HTTP error status. It is a unit/integration boundary test, not a new Traefik or Envoy host, client-wire, CRS or H2 receipt.

Native-H1-Safe candidate `t07nativeh1safe20261211d` ran against Parent `149e9a6de88723594632e46566e46d94e4f07c34` and Framework `6367946c0a43d20f0a17172a87fa1c8102b71028`. Its source stage exited 0 and all 11 selected cases passed with verified host process, readiness, client interaction and cleanup. The canonical result is nevertheless FAIL and the enclosing command exited 2 because the Framework worktree changed during the run. The result is retained without promotion; a clean final-commit retake is required. Task run `t07-resume-20261211` contains the artifact-relative receipt `host-native-safe-candidate/native-run-d.exit.json` and the result `host-native-safe-candidate/evidence/no-crs-evidence/traefik/t07nativeh1safe20261211d/result.json`.

Native-H1-Safe candidate `t07nativeh1safe20261211e` ran against clean Parent `a285df1b62b834a24af3347a5542d102a45b245d` and Framework `67b093e5d4362f228598ea14d5fff579d65626b0`. The enclosing command exited 0 and the canonical result is PASS: 11/11 cases passed, with 0 FAIL, BLOCKED, NOT_EXECUTED or UNSUPPORTED cases. Host process, readiness, client interaction, configuration, result and cleanup were confirmed, with Traefik 3.7.17. Task run `t07-resume-20261211` contains the artifact-relative receipt `host-native-safe-candidate/native-run-e.exit.json` and result `host-native-safe-candidate/evidence/no-crs-evidence/traefik/t07nativeh1safe20261211e/result.json`. This result certifies those revisions only. The later root recipe compatibility change requires another clean final-commit retake; the full Chat 07 closure remains pending.

## Known limitations

The reused external SDK cache was sufficient for local compilation and unit execution, but this run did not independently rebuild libModSecurity from the current revision. The earlier PR analysis assessed the literal-label commit, but current-head CI and SonarCloud must be repeated after the Make edits. The successful candidate e predates the root recipe compatibility change, so the final-commit host retake remains required.

## Remaining risks

The analyzer may continue reporting one or more callback paths despite the explicit switch. In that case the current-head flow and actual sink must be rechecked without suppressing a rule or declaring a false positive by shortcut. The failed Parent Native target workflow cited here belongs to base `master` revision `958c99a0c6641ec3e9e368204eab5083d2873b91`; it does not establish the gate status of the later `master` revision `981db3395832765d5a353e19408b1a51d7b0ba65`.

## Checks not run and rationale

Final-head PR/CI/SonarCloud, a clean Native-H1-Safe retake after the root recipe compatibility change and the remaining Chat 07 host/closure obligations are pending. The 14-test local result does not replace those checks.

## Final diff and review status

Source diff and static table/switch parity were reviewed locally. Parent documentation, links, Change Record validation, the pinned build-wiring checker, all 14 archived selected-runner tests and the local diff check passed after the root recipe compatibility change. The subsequent Traefik runner correction also passed the pinned architecture checker, all 14 archived selected-runner tests, documentation and Record checks, and an actual hostile-interpreter runner probe. Those checks cover local edits; final-commit staged-diff and review checks, current-head CI and SonarCloud, the host retake and merge remain pending. PR #516 is open; this record makes no merge or full Chat 07 completion claim.
