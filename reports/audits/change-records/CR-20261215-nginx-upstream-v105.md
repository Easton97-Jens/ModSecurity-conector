# Change Record: CR-20261215-nginx-upstream-v105

**Language:** English | [Deutsch](CR-20261215-nginx-upstream-v105.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261215-nginx-upstream-v105 |
| Date (UTC) | 2026-12-15 |
| Base revision | `9291def8e6b55d22b21227cdfe7e77fea921fd63` |

## Motivation and problem statement

Review the twelve advisory classes in upstream [PR #452](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/452) at
`8fc992d721b82261831f986d76187aa57d84ec95` for the Parent NGINX connector; the Parent has its own Common
transaction and cleanup architecture. Also select the related earlier #439
and #398 code changes.

## Acceptance criteria

Keep complete requests and the Parent policy ownership intact; resolve read
references and interrupted waits; prevent technical failures from routing to
uninspected backends; do not mistake subrequest boundaries, encoded bytes or
interrupted responses for complete Phase-4 inspection. Keep normal native
audit, explicit Early Hints policy and release configuration error memory.

## Implementation decision and rationale

See the [origin map](../../../connectors/nginx/ORIGIN.md) for all twelve
advisory dispositions. Existing descriptor reads, nullable body processing,
error-page rule disposition and location policy identity are retained. The
Common mapper requires valid original request metadata, so incomplete metadata
and refused framing fail closed rather than being represented as empty
strings. Incomplete request prefix evaluation does not authorize forwarding.
Interrupted response audit is native-only and does not fabricate a Common P4
completion or apply a late rule intervention. Encoded responses omit body
bytes and their normal phase4_completion event. The Parent base version is
not relabeled as upstream v1.0.5.

## Changed files

The NGINX access, common context, mapper, module, header, body and logging
sources; SOURCE_MAP.json, README and ORIGIN EN/DE pairs; optional
`ci/tools/test-nginx-upstream-v105.py`; this record pair.
No change to Common, Framework, MRTS, gitlinks, default case inventory or CI.

## Commands executed

- `python3 ci/tools/test-nginx-upstream-v105.py`: passed; C17 compilation
  with `-Wall -Wextra -Werror` and selected production functions exercised
  against stubbed host state (read lifecycle, failed read, refused framing,
  URI method, technical status, encoding list, and header framing).
- Baseline control: compiled the previous request post-handler/read-start
  functions into the same local fixture; asynchronous reference assertion
  failed as expected before the fix.
- JSON source map parsing and scoped diff whitespace check: passed.

## Security impact

Technical request and redirect failures cannot intentionally forward an
uninspected body through a configured backend error page. Loss of native
response EOS is visible, and encoded content is not falsely claimed as
inspected. Upstream Content-Encoding and Range forwarding still need explicit
operator configuration as described in the README.

## Runtime evidence

Stubbed C17 fixture only. No native NGINX host execution or full module build
is claimed; mandatory current-head CI and security gates remain in force.

## Known limitations

No native NGINX/ModSecurity SDK or prepared runtime in this environment.
Local RTK and Sonar are explicitly waived for this draft by the repository
owner; hosted checks remain unchanged. The repository-specific workstation
goal-execution skill is not installed here. Early Hints configuration-time
warning from upstream is not imported.

## Remaining risks

Exact host lifecycle, protocol and native audit behavior must be confirmed by
the appropriate CI/runtime checks. In particular P3 queued error page,
interrupted P4 audit, encoded bodies, internal redirects and older NGINX
builds are not yet host-verified.

## Checks not run and rationale

Full module build, native regression tests, H1/H2/H3 matrix, bilingual-check
script, Sonar and RTK are not run in this limited GitHub-backed environment.
Do not promote this draft to verified_pr on the fixture alone.

## Final diff and review status

Scoped candidate for a draft PR. No master merge or CI success asserted.

## PR #568 CI and Sonar follow-up

The first hosted head `8ca952bc826f8ed221b57a5e0e10fb014268520a` passed
its SonarCloud Quality Gate (12 maintainability issues, no security hotspots),
but the pinned Framework rejected nine source-structure contracts and the
Parent SPDX checker rejected the fixture header. This follow-up resolves the
source-level findings through const-correct reads, error-message copying,
split coding-token and header-preparation helpers, and explicit audit timing.
The encoded-body observation validates memory and file spans before accounting;
it never calls the native append route. The SPDX line now follows the shebang.
The opt-in C17 fixture also exercises encoded memory/file spans and preserves
ordinary native append routing.

The originally pinned Framework check was reproduced against the old Parent
and the new source. A separately delivered Framework candidate accepts both
source shapes locally. The Parent gitlink and revision pins remain unchanged:
the dedicated submodule-update PR must integrate the reviewed Framework first.
The hosted Sonar encoding warning had no attributable source location in the
available diagnostic output; all changed source files decode as UTF-8. No
scanner configuration, threshold, validator or workflow is disabled. Hosted
checks and the Quality Gate must be verified for the follow-up head.
