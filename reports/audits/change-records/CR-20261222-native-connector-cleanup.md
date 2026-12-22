# Retire obsolete connector paths and harden native C configuration

**Language:** English | [Deutsch](CR-20261222-native-connector-cleanup.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-native-connector-cleanup |
| Date (UTC) | 2026-12-22 |
| Base revision | 2c2e6277898b009fd421dde44e5734e23d041093 |

## Motivation and problem statement

The product already retains Apache, NGINX, HAProxy HTX and patched lighttpd. Remaining Parent maintenance slots, guide templates and current Common documentation still referenced removed Envoy/Traefik implementations.

## Acceptance criteria

Remove retired-only maintenance and documentation paths; preserve native C/C++ product routes and necessary build/test/CI infrastructure; verify bounded compatibility with the newest official GitHub libModSecurity. Keep Framework integration and its dedicated gitlink-update workflow independent.

## Implementation decision and rationale

Delete the Envoy-only Go component updater and its removed-module coupling from generic language maintenance. Limit generator registries and workflow projections to retained hosts. Remove the unused Traefik provenance error label while keeping the bounded unknown-source fallback. Correct current EN/DE Common guides and contracts; preserve shared native transaction, companion and resource controls.

The Common runtime configuration parser now classifies the six ASCII whitespace bytes explicitly and emits fixed diagnostics instead of copying configuration keys into error text. This addresses four older findings in the native lighttpd Sonar project while retaining all configuration rejection and size checks.

## Changed files

Parent maintenance policies/tools, guide and repository-inventory generators, Sonar architecture projection, Common runtime/unit test and three EN/DE Common documentation pairs. The prerequisite synchronizer changes belong to PR #582; this dependent diff adds only its own paired Change Record. No Framework gitlink or dependency pin is changed.

## Commands executed

Built official libModSecurity 3.0.19, commit 3e7c72a5da28805b9b39b1f08da86eebe4b48aa1, with its pinned submodules. Built all four native routes and verified their dynamic library resolution. Common unit runner MODE=all passed three tests in plain and ASan/UBSan/leak-detection modes with C17, -Wall -Wextra -Werror -Wconversion; parser31 cases passed per mode. Candidate Framework admission and focused maintenance tests were validated separately. Final syntax, record and diff checks are recorded in the PR check results.

The new public-runtime configuration regression fails the original parser on a control-character key. After the fix, the complete Common MODE=all run passes all three tests in plain and ASan/UBSan/leak modes against libModSecurity 3.0.19. It additionally checks valid whitespace, all 128 high-byte key prefixes, diagnostic isolation and null/one-byte error buffers. Eight Framework Common-source tests passed.

## Security impact

Native path/worker authority, closed input parsing, provenance, redaction, resource bounds, compiler diagnostics and mandatory CI gates remain enforced. Generic Go toolchain maintenance remains infrastructure; it no longer requires a deleted Envoy module. No diagnostic source, action digest or dependency version is silently reauthorized.

## Runtime evidence

Actual bounded HTTP/1 traffic used pinned Framework 412e200b harnesses with the newly built library: Apache 2.4.66 and NGINX 1.31.11 Allow/P1/P2; HAProxy 3.2.28 HTX compact P1–P4/Safe with barrier/first-byte checks; patched lighttpd 1.4.85 standalone P1 Allow/Block/configuration/cleanup. Each task-owned host was stopped. The Apache installed test host differs from configured httpd source pin 2.4.72.

## Known limitations

This topic is stacked on PR #582 and depends on Framework retirement PR #309. The old Framework gitlink still snapshots the removed updater and retired adapter sources. Its old-pin admission cannot qualify this final cleanup; adopt the separately reviewed Framework through Update submodules before final Parent integration.

## Remaining risks

Final committed Parent/Framework runtime-pair qualification and current-head hosted checks remain integration prerequisites. The read-only version audit found newer dependencies/tools and upstream NGINX connector v1.0.6; those are listed in external evidence and are not upgraded or imported by this cleanup.

## Checks not run and rationale

No full CRS, H2/H3, historical I12 or lighttpd P2–P4 campaign was run. Those require selected host/protocol evidence. Historical reports remain historical. Unused documentation generators are corrected at their source without creating nonexistent guide pages.

## Final diff and review status

The change is delivered from an isolated topic worktree as a dependent Draft PR. The user authorized Framework #309, the dedicated Update submodules workflow and Parent #582/#585 integration after green mandatory checks. Parent #582 has merged. Original worktree and MRTS remain preserved; current-head CI and Quality Gates are still mandatory.
