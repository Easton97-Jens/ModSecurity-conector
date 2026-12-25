# Change Record: CR-20261225-readme-connector-status

**Language:** English | [Deutsch](CR-20261225-readme-connector-status.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-readme-connector-status |
| Date (UTC) | 2026-12-25 |
| Base revision | `267adf73ef8692085a8a2d495af995327a597f6b` |

## Motivation and problem statement

The root README listed the connector profiles but did not say what each one does today. Readers had to combine several documents to find out whether a profile works and which gaps it has.

## Acceptance criteria

- The root README shows the status of every logical profile near the top, in English and German.
- Every statement about behavior comes from a measurement of the base revision.
- The text separates development measurements from recorded runtime evidence.

## Implementation decision and rationale

A table with one row for each profile follows directly after the introduction. It names the state, the result of phases 1 to 3, the Phase 4 result for a small response, and the known gaps. Planned changes stand in a separate sentence, so that the table contains only current behavior.

The `capabilities.json` files were not used as a source, because some of their values do not match the measured behavior.

## Changed files

- `README.md` and `README.de.md`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only. Hosts: Apache httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.29, Envoy 1.40.2, Traefik 3.8.3, lighttpd 1.4.85, and libModSecurity 3.0.19.

| Check | Result |
| --- | --- |
| Build of all connectors from the base revision | 0 errors, 0 warnings |
| Comparison of nine profiles with the shipped Safe and Strict examples, 52 probes each | the values in the table |
| Request bodies from 4000 bytes to 3 MiB, header values from 4000 to 8000 bytes, 8 to 120 parallel requests | the limits in the table |
| Repository documentation checks | same result as on the base revision |
| `gitleaks git` for this commit | no leaks found |

## Security impact

Documentation only. The table names functional limits that users need to know before they choose a profile.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- The comparison used HTTP/1.1 only.
- The HAProxy build contained the pending change for unique transaction IDs, which does not affect the measured behavior.
- `haproxy-spoe-spop` was not measured, because it will be removed.
- `traefik-forwardauth` could not be measured, because Traefik does not load the shipped example.

## Remaining risks

The table becomes outdated when a connector changes. A change to the behavior of a profile must update its row.

## Checks not run and rationale

- Selected-core runtime lifecycle: it needs its own run and does not affect this documentation change.
- Local Sonar secrets scan: `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
