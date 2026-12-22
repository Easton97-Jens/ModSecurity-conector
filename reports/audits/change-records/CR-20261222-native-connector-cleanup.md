# Retire obsolete connector paths and harden native C configuration

**Language:** English | [Deutsch](CR-20261222-native-connector-cleanup.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-native-connector-cleanup |
| Date (UTC) | 2026-12-22 |
| Base revision | 399769a2d40f854c73076062767064130fa73caf |

## Motivation and problem statement

The product retains Apache, NGINX, HAProxy HTX and patched lighttpd. Residual Parent maintenance registrations, guide templates and current Common documentation still referenced removed Envoy/Traefik implementations.

## Acceptance criteria

Remove retired-only maintenance and documentation paths; preserve native C/C++ product routes and necessary build/test/CI infrastructure; verify bounded compatibility with the newest official GitHub libModSecurity. Adopt the separately reviewed Framework through the dedicated Update submodules workflow.

## Implementation decision and rationale

Delete the Envoy-only Go component updater and its removed-module coupling from generic language maintenance. Limit generator registries and workflow projections to retained hosts. Remove the unused Traefik provenance error label while keeping the bounded unknown-source fallback. Correct current EN/DE Common guides and contracts; preserve shared native transaction, companion and resource controls.

The Common runtime configuration parser now classifies the six ASCII whitespace bytes explicitly and emits fixed diagnostics instead of copying configuration keys into error text. This addresses four older findings in the native lighttpd Sonar project while retaining all configuration rejection and size checks.

## Changed files

Parent maintenance policies/tools, guide and repository-inventory generators, Sonar architecture projection, Common runtime/unit tests and three EN/DE Common documentation pairs. This diff adds one paired Change Record. Framework adoption and its revision-pin updates were integrated separately in PR #591 and are inherited from master; this PR has no Framework gitlink or dependency-pin delta against its base.

## Commands executed

Built official libModSecurity 3.0.19, commit 3e7c72a5da28805b9b39b1f08da86eebe4b48aa1, with its pinned submodules. Built all four native routes and verified their dynamic library resolution. Common unit runner MODE=all passed three tests in plain and ASan/UBSan/leak-detection modes with C17, -Wall -Wextra -Werror -Wconversion; parser31 cases passed per mode.

The public-runtime configuration regression fails the original parser on a control-character key. The fixed complete Common run passes against libModSecurity 3.0.19, including valid whitespace, all 128 high-byte key prefixes, diagnostic isolation and null/one-byte error buffers. Eight Framework Common-source tests passed. Candidate admission, maintenance, documentation and source-binding checks were also exercised. Final committed-pair and current-head check outcomes are retained in run evidence and the PR checks.

## Security impact

Native path/worker authority, closed input parsing, provenance, redaction, resource bounds, compiler diagnostics and mandatory CI gates remain enforced. Generic Go toolchain maintenance remains infrastructure and no longer requires a deleted Envoy module. No diagnostic source, action digest or dependency version is silently reauthorized.

## Runtime evidence

Actual bounded HTTP/1 traffic with Parent bc8eab70 and official Framework 68ff91f6 used the newly built library: Apache 2.4.66 and NGINX 1.31.11 Allow/P1/P2; HAProxy 3.2.28 HTX compact P1–P4/Safe with barrier/first-byte checks; patched lighttpd 1.4.85 standalone P1 Allow/Block/configuration/cleanup. Each task-owned host was stopped. The installed Apache test host differs from configured httpd source pin 2.4.72.

The ordinary master merge introduces no connector source changes. The fixed retired-body-policy diagnostic preserves the generator's established 'was removed' marker and native-rule migration guidance. The adopted Framework c8a56db5 adds only two development requirement declarations to the tested Framework; executable source and canonical CI locks are unchanged. Final committed-pair execution is recorded separately.

## Known limitations

This is bounded HTTP/1 compatibility evidence. It does not qualify every host configuration, protocol or product capability. Historical reports remain historical. Removed documentation paths are corrected at their generator source without creating nonexistent guide pages.

## Remaining risks

Final committed-pair validation and current-head hosted checks remain integration requirements. The read-only version audit found newer dependencies/tools and upstream NGINX connector v1.0.6; these are listed in external evidence and are not upgraded or fully imported by this cleanup.

## Checks not run and rationale

No full local CRS, H2/H3, historical I12 or lighttpd P2–P4 campaign was run. Those require selected host/protocol evidence. Hosted CRS checks using the repository's configured library do not replace the scoped local tests against libModSecurity 3.0.19.

## Final diff and review status

The change is delivered from an isolated topic worktree against master after separate integration of Framework #309 and Parent #582/#587/#588/#590/#591. The user authorized the task-owned master integration after green mandatory checks. The original checkout and MRTS are preserved during implementation; final restoration and current-head CI/Quality Gates remain required.
