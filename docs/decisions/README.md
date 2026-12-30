# Architecture decision records

**Language:** English | [Deutsch](README.de.md)

## Quick orientation

Architecture Decision Records (ADRs) explain **why** durable technical choices
were made. They are not runtime-status reports. Use an ADR when a decision
should remain understandable after the implementation details change; use the
current connector/build/testing documentation for present behavior and current
run evidence for observed outcomes.

## Purpose and scope

This directory is the lightweight Architecture Decision Record (ADR) home for
the connector product monorepo. It records durable decisions whose alternatives,
security impact, test/evidence impact, and documentation impact must remain
reviewable. It is not a place for generated reports, runtime artifacts, or a
retroactive rewrite of history.

No versioned ADR process or individual ADR was present when this directory was
created. This README establishes the process; it is not itself an ADR.

## When to create an ADR

Create an ADR before or with a material decision that changes a repository
boundary, a shared product contract, a lifecycle invariant, a security
boundary, or the location/meaning of reusable tests and evidence. Keep a
small implementation detail in its owning change record unless its rationale
will guide later cross-connector work.

Each ADR is versioned in this directory as an English/German pair named
`ADR-<number>-<short-slug>.md` and `ADR-<number>-<short-slug>.de.md`. Keep
technical literals, status, date, links, code blocks, and tables equal in both
files. Record the associated Change Record and update affected concept,
architecture, configuration, security, and connector documentation.

## Required template

Use this template for every new ADR. Replace every angle-bracket placeholder.

~~~text
# ADR-<number>: <title>

## ID
ADR-<number>

## Status
proposed | accepted | superseded | deprecated

## Date
YYYY-MM-DD

## Context
<problem, constraints, and evidence boundary>

## Decision
<decision and scope>

## Alternatives
<alternatives and why they were not selected>

## Consequences
<positive, negative, migration, and ownership consequences>

## Security impact
<trust, data, limits, failure, and residual-risk impact>

## Test and evidence impact
<required contract tests, runtime evidence, and non-claims>

## Affected documentation
<paths that must be updated>
~~~

## Existing records

Status `accepted` records a decision, not a complete implementation or Runtime acceptance. Each record identifies remaining evidence. ADR-001/002 have not been created; new IDs must not overwrite existing records.

| ID | Decision | Implementation boundary |
| --- | --- | --- |
| [ADR-003](ADR-003-shared-p1-p4-lifecycle-semantics.md) | Shared P1–P4 semantics | Independent profile/host acceptance remains required. |
| [ADR-004](ADR-004-rpath-and-zeroize.md) | Final SDK linking and secure erasure | Inspect each final ELF/runtime artifact; no inferred host acceptance. |
| [ADR-005](ADR-005-native-host-bindings.md) | Native host and distinct service profiles | Target topology; native ABIs and full evaluation remain open. |
| [ADR-006](ADR-006-rust-library-selection.md) | Libraries selected for actual requirements | Selection rule; complete candidate/QA audit remains open. |
| [ADR-007](ADR-007-parallel-processing.md) | Ordered transactions and bounded parallelism | Multi-core workers and FFI evidence remain open. |

## Evidence boundary

An ADR may cite code, configuration, tests, reports, or a Change Record, but
it must distinguish `verified`, `documented_not_runtime_verified`,
`compatibility_only`, `unknown`, and `out_of_scope` claims as defined by
[the repository concept](../repository-concept.md). An ADR does not make a
runtime PASS or production-ready claim without its scoped canonical evidence.
