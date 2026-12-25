# Change Record: CR-20261225-connector-behavior-target

**Language:** English | [Deutsch](CR-20261225-connector-behavior-target.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-connector-behavior-target |
| Date (UTC) | 2026-12-25 |
| Base revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation and problem statement

The README shows how the connectors differ, but no page says which behavior is correct. The connectors cannot be aligned without a common target.

## Acceptance criteria

- One page names the expected result for every phase and for `off`, `safe`, and `strict`.
- The page separates the target from the current state.
- `envoy-ext-authz` and `traefik-forwardauth` are named as limited variants.
- HTTP/3 is a target for every host that supports it.
- The operator can send the Phase 4 log to a separate log, to the general log, or switch it off.

## Implementation decision and rationale

- The Phase 4 results follow the page that `master` already contains for four connectors. This includes `off`, where a response of up to 64 KiB also waits.
- The limits are minimum values: 1 MiB request body, 90 additional headers, 120 parallel requests.
- Considered: adding the target to the README. The README describes the current state, and mixing both would hide the gaps.

## Changed files

- `docs/connector-behavior-target.md` and `docs/connector-behavior-target.de.md`
- `docs/README.md` and `docs/README.de.md`
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Framework checks `check-bilingual-docs.py` and `check-doc-links.py` | Exit 0 |
| Comparison of NGINX 1.31.11 and Apache 2.4.58 with the target, HTTP/1.1 and HTTP/2 | `safe` and `strict` meet the target with the response hold of pull request 606; `off` does not yet |

## Security impact

None. The change contains documentation only.

## Runtime evidence

None collected or claimed. The comparison is a developer check.

## Known limitations

- `make check-connector-parity` is available after the Framework change `CR-20261225-connector-parity` is merged and the pin is updated.
- `docs/phase4-mode-budget.md` describes the current behavior of `off`, which differs from the target.
- The status for a request above a size limit is still open.

## Remaining risks

None beyond the limitations.

## Checks not run and rationale

- HAProxy, Envoy, Traefik, and lighttpd were not compared with the target yet.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request.
