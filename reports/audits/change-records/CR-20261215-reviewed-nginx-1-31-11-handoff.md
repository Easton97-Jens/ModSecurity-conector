# Change Record: CR-20261215-reviewed-nginx-1-31-11-handoff

**Language:** English | [Deutsch](CR-20261215-reviewed-nginx-1-31-11-handoff.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261215-reviewed-nginx-1-31-11-handoff |
| Date (UTC) | 2026-12-15 |
| Base revision | `5b792d519b28019addab7f87929c31aea5142e20` |

## Motivation and problem statement

[Update submodules run 49427043548](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/49427043548) rejected the Framework candidate `f6db24d6ff9a0dfcc0206f6f6682a733b0fb48d6` while checking `NGINX_RELEASE_TAG` against the retained Framework `747f3856a10047e7c4e3997fbc2997ab93940b07`. The candidate consistently specifies NGINX 1.31.11; the retained Parent full-smoke caller and old Framework still specify 1.31.8.

## Acceptance criteria

- The exact transition checks the old locked projection and the proposed new projection, with the original Parent policy, immutable blob parser and MRTS verification retained.
- The unprotected manual full-smoke tuple changes only when the exact Framework revision pair advances; the ordinary Framework lock and other projections remain synchronized by the existing updater.
- Unknown releases, wrong digests, missing approval, ambiguous assignments and changed provenance policy continue to fail closed. No direct gitlink change or protected-broker change in this repair PR.

## Implementation decision and rationale

Use a Parent-owned one-time literal tuple for the exact old and new Framework revisions. The verifier uses the original committed Framework parser to check the prospective immutable data, and the publisher's existing trusted reconstruction renders the same exact caller bytes. No candidate executable or new generic NGINX source field is introduced. If Framework master moves before the updater runs, the new commit pair requires separate review.

## Changed files

- `ci/lib/reviewed_nginx_transition.py`
- `ci/tools/verify-framework-candidate-contract.py`
- `ci/tools/sync-framework-component-versions.py`
- `ci/tools/test-reviewed-nginx-transition.py`
- `docs/reviewed-version-upgrades.md`, `docs/reviewed-version-upgrades.de.md` and this EN/DE Change Record.

## Commands executed

In an isolated scratch copy of the fetched Parent sources (not the operator's RTK checkout), Python syntax parsing passed for all five copied Python modules; the focused regression `python3 probe/ci/tools/test-reviewed-nginx-transition.py -v` passed 3/3 tests. An independent data probe, `python3 probe/probe.py`, reproduced the original release-tag mismatch, verified the retained and prospective tuple using GitHub-fetched exact-revision source data and the old parser, and rejected wrong checksum, wrong release and missing explicit Git/MRTS evidence. A subsequent isolated probe verified the post-sync selected tuple. The Git object and MRTS lookup boundaries in the probe were substituted with captured blob data/stubs; this is not a full Git provenance or Actions result. The first probe exposed a missing nested action fixture, which was fetched before rerunning. The official upstream release tag resolves to `e9b917e3736f8088f5e950cd118a9767760cb3b4`; the asset digest is taken from the consistent Framework projections, not independently downloaded and hashed here.

## Security impact

The generic mutable Source Registry remains unchanged, the protected broker is not modified, and arbitrary candidate NGINX values cannot affect the approved transition. The complete old and new canonical tuples, policy flag, wrapper pin counts, exact Framework/MRTS checks, read-only validator, primary-byte reconstruction and normal publishing gates remain required.

## Runtime evidence

No NGINX build, native WAF test, real Git/MRTS provenance validation or hosted candidate namespace was executed in the scratch environment.

## Known limitations

The required operator RTK and global goal-driven skill are not installed in this chat environment; the approved delivery is a draft PR for inspection. Full repository and Sonar checks, upstream archive digest verification and the official updater on master are outstanding.

## Remaining risks

Review the complete exact Framework delta and official upstream archive, complete CI and Sonar, and separately authorize integration. After that, dispatch the official updater and verify the resulting pin PR. An unrelated later candidate is deliberately not approved by this repair.

## Checks not run and rationale

No operator-local RTK/Secrets/complete repository suite; no full hosted updater or runtime check. Those require the normal repository environment and the reviewed repair on Parent master.

## Final diff and review status

Focused changes and negative controls reviewed; draft only. Neither master nor the Framework/MRTS gitlinks are changed by this PR.
