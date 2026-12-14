# Group same-type Go parameters

**Language:** English | [Deutsch](CR-20261212-go-parameter-groups.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-go-parameter-groups |
| Date (UTC) | 2026-12-12 |
| Base revision | `dae4edfa28b4be2e722bfc56b7a016df58c4ef53` |

## Motivation and problem statement

SonarCloud reported nine `go:S8209` findings in Envoy and Traefik signatures.

## Implementation decision and rationale

Group adjacent same-type parameters with Go's standard syntax. Preserve parameter names, order, types and results.

## Acceptance criteria

- Compile the three affected Go modules and both non-Linux peer-credential fallbacks.
- Check formatting, the scoped diff and applicable CI on the current head.

## Changed files

Five Go source files in Envoy ext_proc, Traefik native middleware and the Traefik response observer.

## Commands executed

`gofmt` and `git diff --check` passed. Offline `go test -mod=readonly ./...` compiled all three modules on Linux and both fallback packages for `darwin/amd64` with `CGO_ENABLED=0`.

## Security impact

Parameter handling and build tags are preserved, including peer-credential verification.

## Runtime evidence

The selected Go packages have no local Go test files. The checks exercised compilation and import resolution.

## Known limitations

The declaration change addresses the nine named findings. The workflow-literal and C shadowing findings are tracked separately in the acceptance report.

## Remaining risks

The exact-head Sonar scan and native target gates still need CI evidence.

## Checks not run and rationale

Native host coverage comes from the controlled acceptance runs, outside the local Go compilation checks.

## Final diff and review status

The five signatures were compared to the base. Names, types, order and results match the original declarations.
