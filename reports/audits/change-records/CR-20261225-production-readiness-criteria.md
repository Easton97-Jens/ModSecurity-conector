# Change Record: CR-20261225-production-readiness-criteria

**Language:** English | [Deutsch](CR-20261225-production-readiness-criteria.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-production-readiness-criteria |
| Date (UTC) | 2026-12-25 |
| Base revision | `e35695dd826a294123a4d02a0d98241082f6f26a` |

## Motivation and problem statement

All four connectors passed the local live tests, but the repository has no rule for when a connector counts as production-ready. The owner decided on 2026-12-25 that all four connectors, Apache, NGINX, HAProxy, and lighttpd, must become production-ready: they run, are hardened, speak HTTP/1.1, HTTP/2, and HTTP/3, handle Phases 1 to 4 in each of the modes `off`, `safe`, and `strict`, and write their own Phase 4 log, whose target the operator chooses. The owner left the target load to this change.

## Acceptance criteria

- One ADR names every criterion that a connector must meet before it may be called production-ready, with a measurable condition for each.
- The functional scope of the owner is the first criterion, including the choice between the own log and the general log of the host.
- The ADR states how Apache and lighttpd, whose hosts have no released HTTP/3, reach HTTP/3.
- The ADR sets a target load with gates that a load run can pass or fail.
- The ADR covers the upkeep of the patched hosts HAProxy and lighttpd.
- The ADR marks no connector as ready and changes no capability state.
- The README links the criteria in both languages.

## Implementation decision and rationale

- New ADR-006 with eight criteria R1 to R8: functional scope, recorded evidence, regression tests in CI, target load, memory safety and hardening, maintained host build, operations guide, and release.
- HTTP/3 for Apache and lighttpd goes through a documented QUIC front that forwards over HTTP/2. On 2026-12-25 `mod_http3` was only in the httpd trunk and marked experimental, and lighttpd had no HTTP/3. A separate test lane prepares native HTTP/3 for Apache. The owner still confirms this route.
- R5 names the hardening flags that all four builds must use, because only the Apache guide mentions them today.
- The load gates compare a host with and without the connector on the same machine, because absolute numbers depend on the machine. Only one low absolute floor with the CRS remains.
- The label can be withdrawn, so that a ready connector cannot fall behind on security releases unnoticed.
- The ADR number 006 is used because the ADR index proposes the numbers 001, 002, 004, and 005 for other decisions.

## Changed files

- `docs/decisions/ADR-006-production-readiness-criteria.md` and its German companion
- `README.md` and `README.de.md`: link to the criteria in the status section
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| `make check-bilingual-docs` | Pass |
| `make check-doc-links` | Pass |
| `make check-variable-documentation` | Pass |
| `make report-governance` | Pass |
| `ci/tools/new-change-record.py check` | Pass |
| `git diff --check` | Pass |

## Security impact

The change adds documentation only. It changes no code, configuration, or test. The criteria raise the bar for a production label: memory safety, uniform hardening flags, a deadline of 14 days for security releases of host, engine, and QUIC front, and documented behavior when the engine fails.

## Runtime evidence

Not applicable. The change makes no runtime claim. Every connector stays at `implemented_not_asserted`.

## Known limitations

- The load gates are starting values set without a measurement. The first load run can show that a gate needs an owner decision.
- The criteria R3, R4, and R5 need tooling that does not exist yet: Framework cases for the live tests, a load harness, and a sanitizer build.
- HAProxy has no switch for the general log yet, which R1 requires.
- The HTTP/3 route for Apache and lighttpd waits for the confirmation of the owner.

## Remaining risks

- The reference machine with 4 CPU cores may not match the machines of an operator. The relative gates limit this risk.
- The QUIC front for Apache and lighttpd is a further component that parses requests before the host.

## Checks not run and rationale

- No build and no host test, because no code changed.

## Final diff and review status

The complete diff was read. Links, the EN/DE pairs, and whitespace were checked.
