# Change Record: CR-20261214-connectors-phase2-body-visibility

**Language:** English | [Deutsch](CR-20261214-connectors-phase2-body-visibility.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-connectors-phase2-body-visibility |
| Date (UTC) | 2026-12-14 |
| Base revision | `04527454e6f4f8a67f97cf62b06b8e28490c76a6` |

## Motivation and problem statement

An external evaluation on 2026-12-12 found that the user guides do not state, per route, when the upstream receives request-body bytes relative to the Phase 2 verdict. This matters because a Phase 2 block only protects the backend on routes that hold the body. Documentation-only change.

## Acceptance criteria

Each connector guide states its selected route's request-body visibility relative to the Phase 2 verdict, names the existing opt-in hold or buffered mode where one exists, and links to its source of truth. The connector README points to these statements.

## Implementation decision and rationale

One uniform subsection `Request body before the Phase 2 verdict` per guide instead of a new document, so the statement lives with the route's architecture and limitations. Statements follow the merged opt-in modes (HAProxy `request-body-mode buffered`, Envoy `EXT_PROC_REQUEST_BODY_MODE=BUFFERED`, Traefik request hold) and the existing lighttpd/NGINX behavior. The Apache pre-forward gate is named as design-only with a link to its plan.

## Changed files

- `docs/connectors/nginx.md` and `docs/connectors/nginx.de.md`
- `docs/connectors/apache.md` and `docs/connectors/apache.de.md`
- `docs/connectors/haproxy.md` and `docs/connectors/haproxy.de.md`
- `docs/connectors/envoy.md` and `docs/connectors/envoy.de.md`
- `docs/connectors/traefik.md` and `docs/connectors/traefik.de.md`
- `docs/connectors/lighttpd.md` and `docs/connectors/lighttpd.de.md`
- `docs/connectors/README.md` and `docs/connectors/README.de.md`
- this EN/DE Change Record pair

## Commands executed

- `check-bilingual-docs` (Framework Makefile target): passed, 514 bilingual pairs checked.
- Parent CI bilingual check (`connector_suite/.../check-bilingual-docs.py`): `bilingual docs ok`.
- `check-repository-path-references.py` (parent CI copy): `PASS`.
- `git diff --check`: clean.

## Security impact

None. No code, configuration default, check, or evidence file is changed; the documentation now names existing Phase 2 exposure limits instead of implying blocking semantics where routes stream.

## Runtime evidence

None. No connector host execution belongs to a documentation change; the statements describe merged source behavior and are not runtime proof.

## Known limitations

The Apache pre-forward gate remains design-only (`apache-phase-gate-plan.md`); until it is implemented and host-verified, Apache streaming exposes inspected buckets to the handler before the P2 verdict. The Traefik hold is experimental; the Envoy buffered mode is evidence-scoped. No statement in this change asserts a runtime result.

## Remaining risks

The statements must be kept in sync when the Apache gate, the Traefik hold semantics, or Envoy buffered mode change. Capability manifests that describe a compatibility profile are unchanged by this record.

## Checks not run and rationale

`check-doc-links` was run against the Framework tree only; the parent lint workflow runs `check-bilingual-docs` and `check-repository-path-references`, both executed here. No runtime, framework matrix, or Sonar run belongs to this documentation change.

## Final diff and review status

Draft for review. Documentation only; no Framework, MRTS, gitlink, workflow, or source change.
