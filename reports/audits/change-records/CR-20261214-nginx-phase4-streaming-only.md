# Change Record: CR-20261214-nginx-phase4-streaming-only

**Language:** English | [Deutsch](CR-20261214-nginx-phase4-streaming-only.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-nginx-phase4-streaming-only |
| Date (UTC) | 2026-12-14 |
| Base revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation and problem statement

The native NGINX connector can defer approved response headers for small local responses so P4 can intervene before commit. This opt-in profile must not wait for P4.

## Acceptance criteria

With the flag on, approved P3 headers are released directly; with it off, local deferral remains. Proxied release and P4 inspection are unchanged.

## Implementation decision and rationale

Add inherited `modsecurity_phase4_streaming_only`, default `off`, for HTTP, server, and location scope. Read it only in the native header-release decision.

## Changed files

The NGINX common header, module and header filter; `docs/connectors/nginx{,.de}.md`; this record pair.

## Commands executed

C17 `-Werror` syntax checks passed for both changed translation units with NGINX 1.28.0 and libModSecurity `1925753` headers. The extracted header-release function passed three C fixture cases: default local, opt-in local and proxy. On the first PR head, `nginx-exact-head` succeeded.

## Security impact

No inspection bypass or phase-order change. In opt-in mode, late Safe or Strict outcomes still follow their configured policy; sent bytes cannot be recalled.

## Runtime evidence

The isolated C fixture validates the release branch only; no linked local host evidence.

## Known limitations

Native NGINX only. A successful build or structure job is not a wire-level result.

## Remaining risks

Validate the configured mode with a disposable host before treating release timing as established.

## Checks not run and rationale

No linked NGINX run or wire-level check was performed locally; local work used header compilation and a C fixture.

## Final diff and review status

Draft PR #550. The bilingual record now follows the canonical schema; the first head showed an unrelated pinned Framework direct-chain check failure.
