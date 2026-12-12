# Group same-type Go parameters

**Language:** English | [Deutsch](CR-20261212-go-parameter-groups.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-go-parameter-groups |
| Date (UTC) | 2026-12-12 |
| Parent base | `dae4edfa28b4be2e722bfc56b7a016df58c4ef53` |

## Motivation and decision

SonarCloud reported nine `go:S8209` findings in Envoy and Traefik. Group consecutive parameters of the same type using Go's standard declaration syntax. Keep each name paired with the same type and preserve parameter order and result types. This changes five Go source files, including the non-Linux peer-credential adapters.

## Acceptance and evidence

`gofmt` and `git diff --check` passed. Offline `go test -mod=readonly ./...` compiled Envoy ext_proc, Traefik native middleware and the Traefik response observer. Both peer-credential fallback packages also compiled for `darwin/amd64` with `CGO_ENABLED=0`. These package selections contain no local Go test files. The exact-head Sonar scan and native target gates are tracked in CI.

The declaration grouping leaves callers, transaction handling, transport and build tags intact.
