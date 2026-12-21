# Testing and evidence

**Language:** English | [Deutsch](testing-and-evidence.de.md)

## Scope

This guide describes how the Rust workspace is tested and what each check can
establish. Passing one layer does not imply that another layer passed. No
host connector is functional yet, so there is no host traffic evidence; this
guide makes no readiness, production, CRS, HTTP/2, HTTP/3 or
complete-matrix claim.

## Test layers

| Layer | Where | Establishes | Does not establish |
| --- | --- | --- | --- |
| Unit tests | `#[cfg(test)]` modules in every crate | The behavior of one module, including its documented deviations from C | Behavior across modules or against a host |
| Exact-output tests | `modsecurity-core` event serialization | Byte-exact output of the JSON serializers against expected strings | Semantic correctness of the input |
| Engine tests | `modsecurity-rs` with the `engine` feature | The binding against a real libModSecurity v3.0.18: rule loading, transactions, interventions, threading | Behavior of a host connector |
| Mock backend | `modsecurity-rs` with the `mock` feature | The binding's API contract without libModSecurity | Engine behavior |
| Documentation build | `cargo doc` with warnings denied | Doc links and doc syntax | Accuracy of the prose |
| Lints | rustfmt, clippy with warnings denied | Formatting and lint rules | Correctness |

`make test-rust` runs all of these; the [build guide](build/README.md) explains
the prerequisites and the [variable reference](reference/variables.md) the
options.

## Differential tests against C

Every ported function names its C origin in its documentation. During porting,
each unit was compared with the C implementation of revision `f6804b6f`: a
seeded generator produced inputs, a C harness and a Rust harness ran them, and
their outputs had to match exactly. Deliberately mutated copies of the C code
(mutants) checked that the comparison detects differences. Deviations that
remain are intended and documented in the module and tested.

The generators and harnesses are local porting tools and not part of the
repository. A differential run proves agreement for the generated inputs only.
The C units that are not fully ported yet remain in `common/` as templates;
see the [Common design note](../common/docs/design.md).

## CI workflows

| Workflow | Checks |
| --- | --- |
| `test-rust.yml` | Builds libModSecurity v3.0.18 from the checksum-verified release and runs `make test-rust` with `CLIPPY=require`, on the MSRV and on stable |
| `lint.yml` | Required documentation, bilingual documentation and SPDX headers |
| `ci-security-codeql.yml` | CodeQL for GitHub Actions and Rust |
| `ci-security-secrets.yml`, `ci-security-osv.yml`, `ci-security-scorecard.yml`, `ci-security-workflow-lint.yml` | Secret scanning, dependency advisories, OpenSSF Scorecard, workflow lint |
| `sonarqube.yml` | SonarQube analysis and Quality Gate |
| `verified-report-governance.yml` | Report governance |
| `update-*.yml`, `cleanup-artifacts.yml` | Maintenance: Python version, Framework submodule, workflow tools, artifact cleanup |

Workflows that call the pinned Framework apply its rules. Some of those rules
still describe the former C tree, for example the Python job inventory and the
C/C++ Sonar profile; updating them is Framework work. The Framework does not
test the Rust crates yet.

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
