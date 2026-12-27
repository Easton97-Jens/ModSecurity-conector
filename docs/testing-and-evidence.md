# Testing and evidence

**Language:** English | [Deutsch](testing-and-evidence.de.md)

## Scope

This guide describes how the Rust workspace is tested and what each check can
establish. Passing one layer does not imply that another layer passed. Scoped
native Apache, NGINX H1/H2, Envoy, HAProxy and lighttpd host runs exist for
their recorded source pairs. They do not qualify the merged head or all
protocols and profiles. Complete Rust profile acceptance remains 0/10; this
guide makes no production, broad parity or complete-matrix claim.

## Test layers

| Layer | Where | Establishes | Does not establish |
| --- | --- | --- | --- |
| Unit tests | `#[cfg(test)]` modules in every crate | The behavior of one module, including its documented deviations from C | Behavior across modules or against a host |
| Exact-output tests | `modsecurity-core` event serialization | Byte-exact output of the JSON serializers against expected strings | Semantic correctness of the input |
| Engine tests | `modsecurity-rs` with the `engine` feature | The binding against the selected real libModSecurity v3.0.19: rule loading, transactions, interventions, threading. Its build script separately enforces API minimum v3.0.18 | Behavior of a host connector |
| Mock backend | `modsecurity-rs` with the `mock` feature | The binding's API contract without libModSecurity | Engine behavior |
| Documentation build | `cargo doc` with warnings denied | Doc links and doc syntax | Accuracy of the prose |
| Lints | rustfmt, clippy with warnings denied | Formatting and lint rules | Correctness |

`make test-rust` runs all of these; the [build guide](build/README.md) explains
the prerequisites and the [variable reference](reference/variables.md) the
options.

## Differential tests against C

Ported units name their C origin in their documentation. An earlier bounded
porting corpus was compared with the C implementation of revision `f6804b6f`: a
seeded generator produced inputs, a C harness and a Rust harness ran them, and
their outputs had to match exactly. Deliberately mutated copies of the C code
(mutants) checked that the comparison detects differences. Its result applies
only to those selected inputs. Later ported code and the incoming
`rust` base need their own differential and host evidence; the old corpus does
not establish whole-project parity.

The generators and harnesses are local porting tools and not part of the
repository. A differential run proves agreement for the generated inputs only.
The C units that are not fully ported yet remain in `common/` as templates;
see the [Common design note](../common/docs/design.md).

## CI workflows

| Workflow | Checks |
| --- | --- |
| `test-rust.yml` | Builds libModSecurity v3.0.19 from the checksum-verified release and runs `make test-rust` with `CLIPPY=require`, on Rust 1.90 and stable |
| `lint.yml` | Required documentation, bilingual documentation and SPDX headers |
| `ci-security-codeql.yml` | CodeQL for GitHub Actions and Rust |
| `ci-security-secrets.yml`, `ci-security-osv.yml`, `ci-security-scorecard.yml`, `ci-security-workflow-lint.yml` | Secret scanning, dependency advisories, OpenSSF Scorecard, workflow lint |
| `verified-report-governance.yml` | Report governance |
| `update-*.yml`, `cleanup-artifacts.yml` | Maintenance: Python version, Framework submodule, workflow tools, artifact cleanup |

Workflows that call the pinned Framework apply its exact selected revision.
Rust-specific adapter and guard tests are developed in the paired Framework
branch. A passing Framework unit or native-loader check proves only that layer;
the Parent/Framework source pair and current-head CI need separate verification.
The dated [handoff](AI-HANDOFF.md) and [NGINX route evidence](../modsecurity-connectors/nginx/README.md#current-stock-host-matrix-2026-12-24)
record bounded H1/H2 results with their original sources and limits, not
complete host acceptance.

## Status vocabulary

| Status | Meaning |
| --- | --- |
| `PASS` | The selected check met its recorded conditions |
| `FAIL` | A required condition was not met |
| `BLOCKED` | A declared prerequisite was unavailable or unsafe (exit code `77`) |
| `SKIPPED` | An optional step did not run, for example clippy with `CLIPPY=auto` when it is not installed |
| `NOT EXECUTED` | The check was deliberately not run |

A build, a passing unit test or a generated report does not turn an unexecuted
host check into `PASS`.

## Local development and safety

Write build, cache and test output outside the checkout (`OUTPUT_ROOT`). A
missing prerequisite is reported as `BLOCKED` rather than silently installed or
replaced by an unrelated system binary.

## Related references

- [Architecture](architecture.md)
- [Build guide](build/README.md)
- [Variables](reference/variables.md)
- [ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.md)
- [Shared transaction and phase contract](../common/docs/transaction-phase-contract.md)
