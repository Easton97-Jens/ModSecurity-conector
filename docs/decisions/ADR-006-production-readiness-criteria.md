# ADR-006: Criteria for production-ready connectors

**Language:** English | [Deutsch](ADR-006-production-readiness-criteria.de.md)

## Quick orientation

This ADR defines when one of the four connectors, Apache, NGINX, HAProxy, and
lighttpd, may be called production-ready. A connector gets the label only when
it meets all eight criteria R1 to R8 below for one release. R1 is the
functional scope that the owner set. R2 to R8 make it provable and operable.
The ADR does not mark any connector as ready.

## ID

ADR-006

## Status

proposed

## Date

2026-12-25

## Context

On 2026-12-25 all four connectors passed the local live tests: Phases 1 to 4
in the modes `safe`, `strict`, and `off`, HTTP/1.1 and HTTP/2, HTTP/3 where the
host offers it, and the OWASP CRS 4.30.0. The [README](../../README.md) still
says that none of them is approved for production use, for three reasons:

- The live tests ran with local scripts that are not in a repository. Nobody
  else can repeat them, and a later change can break the behavior unnoticed.
- No evidence run was recorded. The capability files therefore say
  `implemented_not_asserted`.
- There is no load test and no written rule for when a connector counts as
  ready. [Testing and evidence](../testing-and-evidence.md) defines when a
  single result counts as proven, not when a whole connector does.

On 2026-12-25 the owner decided that all four connectors must become
production-ready and defined what that means: each connector runs, is
hardened, speaks HTTP/1.1, HTTP/2, and HTTP/3, handles Phases 1 to 4 in each of
the modes `off`, `safe`, and `strict`, and writes its own Phase 4 log. The
operator chooses whether that log goes to an own file or to the general log of
the host. The owner left the target load to this ADR.

Two facts of the hosts constrain this:

- Apache 2.4 and lighttpd 1.4 have no HTTP/3. Their capability files say
  `not_implemented` for `http3_downstream` and `http3_quic`. Upstream HTTP/3
  work for Apache is experimental and not part of a 2.4 release; lighttpd has
  HTTP/3 only on its roadmap.
- HAProxy and lighttpd run only as patched hosts. Whoever runs them in
  production also has to keep the patch current when the host publishes a
  security release.

Today Apache and NGINX switch the general log with
`modsecurity_use_error_log` and set the own log with `modsecurity_phase4_log`.
lighttpd sets both in its runtime file with `use_error_log` and `event_path`.
HAProxy has `events-file` for the own log but no switch for the general log.

## Decision

A connector is production-ready for a release when it meets all criteria R1 to
R8 in that release. Each connector is assessed on its own. The four connectors
do not have to reach the label at the same time.

| No. | Criterion | Met when |
| --- | --- | --- |
| R1 | Functional scope | Allow, deny, and redirect work in each of Phases 1 to 4 and in each of the modes `off`, `safe`, and `strict`, over HTTP/1.1, HTTP/2 with and without TLS, and HTTP/3. The connector writes its own Phase 4 log as JSONL, without body content and with the same fields in all four connectors. One setting selects the own log file, the general log of the host, both, or none, with the same meaning in all four connectors. |
| R2 | Recorded evidence | `make no-crs-baseline-<connector>` and `make evidence-check-<connector>` pass with exit code 0 on the same run ID for the release revision. Every capability that the release claims says `verified` and names that run. |
| R3 | Regression tests in CI | The tests of R1, the request body hold, compression, CRS, reload, and aborted clients run as Framework cases. CI runs them for every pull request that changes the connector or `common/`, and a failure blocks the merge. |
| R4 | Target load | The load run below passes every gate. |
| R5 | Memory safety and hardening | The R3 tests and a load run of 10 minutes with 100 connections pass in a build with AddressSanitizer and UndefinedBehaviorSanitizer without a finding. The Common fuzzing passes. CodeQL and Sonar report no open finding of severity high or critical in the connector or in `common/`. All four connectors are built with the same hardening flags: `-fstack-protector-strong`, `-fstack-clash-protection`, `-fcf-protection`, `-D_FORTIFY_SOURCE=3`, PIE, and `-Wl,-z,relro,-z,now`. The host runs its workers without root rights. |
| R6 | Maintained host build | The build takes the host, libModSecurity, the CRS, and the QUIC front of R1 from pinned versions with checked checksums. After a security release of one of them, the pin, the patch of a patched host, and the R3 tests follow within 14 days. CI builds a patched host from its pinned sources and fails when the patch no longer applies. |
| R7 | Operations guide | The connector guide describes installation, a minimal and a CRS configuration, the recommended limits, operation without root rights, file permissions, the choice of log, audit log rotation and data protection, TLS, HTTP/3, reload, upgrade and rollback, what to monitor, the behavior when the engine fails, and the known limitations. Every example configuration passes `make check-config-<connector>`. |
| R8 | Release | A Git tag with a semantic version on `master`. The release notes list for each ready connector the host version, the libModSecurity and CRS versions, the evidence run ID, the load report, and the known limitations. |

### HTTP/3 for Apache and lighttpd

NGINX and HAProxy serve HTTP/3 themselves. The state of the two other hosts on
2026-12-25:

- Apache: `mod_http3` has been in the httpd trunk since 2026-10-30. Its README
  calls it experimental and not for production. No 2.4 release contains it,
  and no date for a backport is known.
- lighttpd: neither 1.4.83 nor 1.4.85 mentions HTTP/3. It is on the roadmap
  without a target version.

For Apache and lighttpd, R1 therefore counts HTTP/3 as met when a documented
QUIC front terminates HTTP/3 and forwards each request over HTTP/2 to the host,
and the R1 tests pass end to end through that front. The front inspects nothing
itself; the connector in the host makes every decision. The front passes the
client address with the PROXY protocol, so that rules see the address of the
client and not that of the front. A separate test lane runs the Apache
connector with the trunk `mod_http3`, so that native HTTP/3 can replace the
front once a 2.4 release contains the module. That lane does not count for R1.
The owner still confirms this route. If the owner picks another one, this
section changes before the ADR is accepted.

### Target load

The load run compares three setups on the same machine. The host runs as a
reverse proxy in front of a small static backend.

| Setup | Content |
| --- | --- |
| A | Host without the connector |
| B | Connector with a small rule set of ten rules |
| C | Connector with the OWASP CRS 4.30.0 at paranoia level 1 |

Each setup runs with 100, 1000, and 5000 concurrent connections, with responses
of 1 KiB and of 64 KiB, and with POST requests carrying a body of 16 KiB. Each
step runs for 5 minutes after a warm-up of 1 minute. HTTP/1.1, HTTP/2, and
HTTP/3 are measured. A soak run keeps 1000 connections with mixed traffic on
setup C for 60 minutes. One request in ten carries an attack that the rules
must deny. The reference machine has 4 CPU cores and 16 GB of memory. The
report records the machine, the operating system, and the versions of the
host, libModSecurity, the CRS, and the load generator.

| Gate | Requirement |
| --- | --- |
| Decisions | Every attack request is denied, and no other request is denied. |
| Stability | No crash, no restarted worker, no out-of-memory message. Setup B and C have no `5xx` response that setup A does not have too. |
| Host limits | At 5000 connections the share of failed or timed-out requests is at most 0.1 percentage points higher than in setup A. |
| Memory | In setup B the host needs at most 128 KiB more memory per concurrent connection than in setup A. Two minutes after the soak run, memory is at most 10 % above the value before it, and the open descriptors are back at their value before it. |
| Overhead | At 1000 connections and 1 KiB responses, setup B reaches at least 50 % of the requests per second of setup A. Its 99th latency percentile is at most 20 ms above that of setup A. |
| Floor with CRS | At 1000 connections and 1 KiB responses, setup C handles at least 1000 requests per second on the reference machine. |
| Regression | Compared with the last recorded load report on the same kind of machine, setup C loses at most 20 % of its requests per second and its 99th latency percentile grows by at most 20 %. |

These values are the starting point. A later update of this ADR may tighten
them. Loosening them needs a decision of the owner.

### Label and withdrawal

The README table and the connector guide show "production-ready since
`<version>`" for a ready connector. The label is withdrawn when R3 fails on
`master` and is not fixed within 7 days, when a security release from R6 is not
followed within 14 days, or when a finding from R5 stays open for more than
14 days.

## Alternatives

- **Label after the local live tests.** Not selected: nobody else can repeat
  those tests, and nothing prevents a regression.
- **Label only Apache and NGINX and keep the patched hosts experimental.** Not
  selected: the owner wants all four connectors in production. R6 makes the
  upkeep of the patches a criterion instead.
- **HTTP/3 only where the host offers it.** Not selected: the owner wants
  HTTP/3 for all four connectors.
- **Patch HTTP/3 into Apache and lighttpd.** Not selected: neither host has
  released HTTP/3 code to build on. An own QUIC stack would be a large new
  attack surface and a permanent maintenance load.
- **Only absolute throughput targets.** Not selected: absolute numbers depend
  on the machine. The gates compare with setup A on the same machine and keep
  only one low absolute floor.
- **An external security audit as a criterion.** Not selected for now: no
  party and no budget exist for it. A later update of this ADR may add it.

## Consequences

- CI time grows: R3 runs the live tests for each connector, and R5 adds
  sanitizer builds. Load runs are made before a release, not for every pull
  request.
- HAProxy and lighttpd need continuous work on their patches. Without that
  work they lose the label after 14 days.
- Apache and lighttpd need a QUIC front for HTTP/3, which operators run and
  update as a further component. Behind the front, rules see HTTP/2 as the
  protocol of a request that the client sent over HTTP/3.
- HAProxy needs a switch for the general log, like the other three connectors.
- The label is no longer permanent. It depends on the current release and on
  the state of `master`.
- Ownership: the Parent owns the criteria, the operations guides, and the
  releases. The Framework owns the reusable live-test runners and the load
  harness.

## Security impact

The label raises the trust that operators place in a connector. The criteria
therefore cover memory safety and hardening (R5), the speed of security
updates for host, engine, and QUIC front (R6), and the documented behavior when
the engine fails (R7).

The Phase 4 log contains metadata only and no body content. When it goes to
the general log of the host, the rights and the retention of that log apply.

Residual risks remain outside the connector: defects in libModSecurity or in
the CRS, false positives of the rules, and backend responses that are already
compressed and therefore not inspected. For Apache and lighttpd the QUIC front
is a further component that parses requests before the host does. Loading
rules from a URL stays switched off. A held response needs up to 64 KiB of
memory per connection. The memory gate of R4 and the host limits bound this.

## Test and evidence impact

- New Framework cases for R1 and the further live tests (R3), including the
  log choice and HTTP/3 through the QUIC front.
- A load harness with a fixed report format (R4).
- A sanitizer build of the connectors and of `common/`, its CI job, and a check
  of the hardening flags (R5).
- One evidence run per connector and release (R2).
- This ADR changes no test result and makes no runtime claim. Until R1 to R8
  are met, every connector stays at `implemented_not_asserted`.

## Affected documentation

- [README.md](../../README.md): status section
- [Operations and security](../operations-and-security.md): R7 and the load
  reports
- [Testing and evidence](../testing-and-evidence.md): load and sanitizer runs
- `connectors/*/TODO.md` and the connector guides under
  [docs/connectors](../connectors/README.md)
