# Connector readiness

**Language:** English | [Deutsch](readiness.de.md)

## Current evidence boundary

<!-- readiness-evidence status=none -->

No runtime run of the selected core is on record for the current sources. The
last selected-core run dates from 2026-07-12; `common/` and `connectors/`
changed after it, so its results were removed from this report. The
[reports index](../README.md#historical-artifacts) names the revision that
still contains them.

Until the selected core runs again, every connector is `NOT EXECUTED` here.
`ci/tools/check-readiness-evidence.py` accepts a `PASS` only together with a
stamp that records the evidence revision and a core completion report.

| Connector | Selected integration | Selected HTTP/1.1 core | Extended catalog | Scope boundary |
| --- | --- | --- | --- | --- |
| Apache | `native-httpd-module` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |
| NGINX | `native-nginx-http-module` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |
| HAProxy | `native-htx-filter` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |
| Envoy | `ext_proc` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |
| Traefik | `native-traefik-middleware` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |
| lighttpd | `patched-native-lighttpd` | NOT EXECUTED | NOT EXECUTED | Selected P1--P4 core only |

The selected core covers P1, P2, P3, P4 rule 1100301, Safe late action,
first byte before EOS, no full response buffer, event privacy, and cleanup.
`make check-six-connector-core-completion` validates the finalized artifacts
of a new run.

## Current technical boundaries

- The selected P4 Safe policy records a post-commit requested `deny` as actual
  `log_only`, with visible HTTP 200, sent headers/body, and no connection
  abort.
- Response-body chunks are ingested incrementally; the selected Phase-4 rule
  is evaluated at end of stream. This is not a per-chunk decision claim.
- Strict post-commit enforcement, HTTP/2, HTTP/3, compression handling, and
  the extended catalog remain separate hardening or evidence work.
- Capability declarations remain machine-readable in the generated
  [connector capability catalog (historical)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/generated/canonical/connector-capabilities.generated.md).
  They are not substituted by prose status labels.

## Current sources of truth

| Topic | Canonical source |
| --- | --- |
| Architecture, runtime-root, transport, and evidence audit | [architecture and evidence audit](../audits/architecture-and-evidence.md) |
| Generated capability declarations | [connector capability catalog (historical)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/generated/canonical/connector-capabilities.generated.md) |
| Connector configuration options | [configuration inventory](../connector-configuration-inventory.json) and the linked example references |

Historical planning, pre-core snapshots, and per-connector No-CRS prose
snapshots were consolidated into these current sources. Git history retains
their chronology without keeping competing current status documents.

## Claims deliberately not made

- production readiness, production hardening, runtime security, or security
  verification;
- CRS verification, CRS completeness, or complete full-matrix verification;
- complete HTTP/2 or HTTP/3 verification; or
- strict post-commit enforcement outside the selected compact core.
