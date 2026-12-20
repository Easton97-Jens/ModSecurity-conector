# Four native C/C++ connectors

**Language:** English | [Deutsch](CR-20261220-four-native-connectors.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261220-four-native-connectors |
| Date (UTC) | 2026-12-20 |
| Base revision | fc1fe1e27729d2a60496c42d3ed97a11ef0ec9ab |

## Motivation and problem statement

The product selected six host families and external compatibility paths. The
requested product scope is four C/C++ integrations built as modules or directly
into the host: Apache APXS, NGINX HTTP module, HAProxy HTX, and patched lighttpd.

## Acceptance criteria

Only those four product connectors remain. The root build, active CI, profile
registry, configuration examples, and documentation select their native paths.
The associated Framework revision must be pinned consistently by Gitlink,
version lock, and CI workflows.

## Implementation decision and rationale

Remove Envoy, Traefik, external HAProxy agent routes, and stock/sidecar
lighttpd product routes. Keep the directly compiled HAProxy HTX filter and
patched lighttpd module. Use a separate Framework PR for its active test scope
and preserve historical specialist definitions outside the default suite.

## Changed files

The connector directories, root Makefile, profile registry, examples,
English/German connector documentation, active CI workflows, version lock,
Framework Gitlink, and current readiness notes were updated. The Framework
change is a prerequisite for the pinned revision in this repository.

## Commands executed

Local checks passed for the generated connector configuration reference and
compiler guides, the four-profile/twelve-variant example matrix, active test
inventory and full specialist archive, Python workflow contract with 46 jobs,
native capability and No-CRS documentation checks, CRS matrix semantics,
changed-file syntax, and git diff --check.

## Security impact

No new host security or CRS qualification is claimed. External-route evidence
is not treated as evidence for HAProxy HTX or another native host.

## Runtime evidence

The selected With-CRS/no-MRTS gate uses Apache and patched lighttpd. NGINX and
HAProxy HTX remain blocked until their own native CRS runtime receipts exist.
This change record contains no new full host runtime result.

## Known limitations

Historical specialist cases remain in the Framework archive for explicit
on-demand selection. The active product and default test paths select four
native hosts.

## Remaining risks

Host builds and live transport behavior still require dedicated integration
runs. GitHub Actions remains the cross-platform integration gate for the PR.

## Checks not run and rationale

Full host runtime tests with ON_DEMAND_TESTS=1 were not run because the
repository requires separate authorization for that mode.

## Final diff and review status

The local diff, Gitlink and CI pins were checked. This change is submitted as
a Draft PR for CI and maintainer review.
