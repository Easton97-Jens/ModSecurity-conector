# Change Record: CR-20261203-lighttpd-stock-review-export

**Language:** English | [Deutsch](CR-20261203-lighttpd-stock-review-export.de.md)

This record covers the Parent entry for a review package; it does not claim Stock host qualification.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-lighttpd-stock-review-export |
| Date (UTC) | 2026-12-03 |
| Base revision | `5e2199dc84c2848bf05251307acdb6b2c4b9a441` |

## Motivation and problem statement

The official Stock-Lighttpd host runner requires an independently issued operator attestation for the exact host, Sidecar, SDK and source tuple. Preparing that tuple by hand makes review and later regeneration error-prone. The Parent needs an explicit, guarded way to build the product Sidecar and Framework smoke, then export review material without issuing the attestation.

## Acceptance criteria

The on-demand target must require explicit Stock host/module paths, an external fresh review output root and SDK paths; use the pinned Framework exporter and native manifests; and leave all host and canonical status unclaimed. The Parent gitlink must name the exact Framework helper commit.

## Implementation decision and rationale

Add a guarded Make target after the existing Stock Sidecar builder. It builds the Framework runtime-begin smoke in a new private build directory and passes its actual test manifest, resolved SDK library, external Stock host and module paths to the Framework exporter. The caller selects a private review parent and the exporter creates its fixed `stock-review` child. Keep the 15-field attestation outside the target and official runner. Pin Framework commit 88a8de24bc8e2bbc01c486560b9493fdf6e8cbec (Framework PR #227); this incorporates the Framework master line now used by Parent master. The checked-in component-version synchronizer updates the Parent revision lock and fixed workflow references to the same commit.

## Changed files

connectors/lighttpd/Makefile adds prepare-lighttpd-stock-artifact-review. The paired Stock Sidecar README explains invocation and limits. The Framework gitlink, component-version lock and fixed CI workflow references are updated to the reviewed helper commit through the repository synchronizer; this paired Change Record documents the Parent boundary.

## Commands executed

The no-opt-in Make invocation exited 2 before building. A make -n rendering with explicit parameters completed. The integrated Framework helper tests passed 23/23 for Stock and 18/18 for patched diagnostic; Framework documentation and generated-archive checks passed. A positive nine-input native review export passed on the first clean PR pair (Parent 7a733001, Framework 0f992b2c); it is revision-bound and does not qualify this updated pair. The synchronizer validated the updated inputs, wrote 23 fixed targets and passed `--check` with no remaining changes. Final-pair native export and Parent checks remain pending at this record update.

## Security impact

The target only prepares review inputs. It does not create an operator attestation, invoke the official host runner, or relax its validation. The exporter rejects mismatched clean source pairs and unsafe artifacts; a same-UID artifact swap after review remains outside its guarantee. ON_DEMAND_TESTS=1 and explicit paths are required before the build.

## Runtime evidence

No new Stock host run is claimed. A previous real Stock host run and artifact review used older source revisions; it cannot qualify this new pair. This target's package must be examined independently before any official runner attempt.

## Known limitations

Stock still needs an external operator-issued attestation for the exact new binary and an official runtime receipt. Patched H1 still needs a protected executable build/SDK handoff, permitted private namespace, independent live-rule provenance and protected P1–P4 evidence. The new Framework helper is diagnostic only.

## Remaining risks

The Parent branch merged current Parent master before updating the gitlink, so Parent integration tests and PR gates must run on the final pair. The review package is mutable by its owner and cannot stand in for operator review. No H2 or production capability is promoted.

## Checks not run and rationale

Current-pair positive export, Parent documentation/build checks, hosted CI and SonarCloud on the final Parent PR head remain pending. The restored Sonar SSH bridge was used for Secrets scans of affected inputs; this is not a complete local code-quality result.

## Final diff and review status

The scoped Make/README/gitlink/synchronized-pin diff was reviewed for opt-in order, exact revision consistency and host/attestation separation. Final integration evidence and delivery state will be retained in PR #499 and the local Lighttpd handoff; no master merge is claimed.
