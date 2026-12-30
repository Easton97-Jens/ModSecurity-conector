# Historical E2d2 verification snapshot

**Language:** English | [Deutsch](E2D2_VERIFICATION_REPORT.de.md)

The inherited document describes an earlier migration snapshot dated
2026-12-21. Its completion statement does not establish completion of the
current Rust migration or qualification of current source/SDK/host combinations.

## Historical reported values

| Item | Value reported by the inherited document |
| --- | --- |
| Runtime differential | 70 comparisons: 20 initial and 50 extended cases |
| Core unit tests | 455 |
| Engine SDK | libModSecurity 3.0.18 |
| Toolchain | Rust 1.93.1; then-declared MSRV 1.88 |
| Reported checks | Format, Core compilation, unit tests and make test-rust |

These are historical claims, not checks rerun for the current checkpoint. The
original drivers and complete evidence would be required to reproduce their
exact scope. They do not prove all-profile host acceptance, full mutation
coverage, project-wide multicore safety or completion of E3/E4.

## Current authority

The checked-in source and [current Change Record](reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md)
describe the current implementation and freshly observed validation. The
[current roadmap](RUST_MIGRATION_EXECUTION_PLAN.md) records remaining work.
Current validation uses the unmodified official GitHub libModSecurity v3.0.19
release; the API minimum remains 3.0.18 and workspace MSRV is 1.90.

Confidential inherited C observations are retained exclusively in the ignored,
private local findings file. This reader-facing snapshot contains no finding
details or release of those observations. Legacy implementations remain
references until their corresponding Rust replacements pass full acceptance.
