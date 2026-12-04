# Connector-Readiness

**Sprache:** [English](readiness.md) | Deutsch

## Aktuelle Evidenzgrenze

<!-- readiness-evidence status=none -->

Für die aktuellen Quellen liegt kein Runtime-Lauf des ausgewählten Kerns vor.
Der letzte Lauf des ausgewählten Kerns stammt vom 2026-07-12; `common/` und
`connectors/` haben sich danach geändert, deshalb wurden seine Ergebnisse aus
diesem Bericht entfernt. Der [Berichtsindex](../README.de.md#historische-artefakte)
nennt die Revision, die sie noch enthält.

Bis der ausgewählte Kern erneut läuft, steht hier jeder Connector auf
`NOT EXECUTED`. `ci/tools/check-readiness-evidence.py` akzeptiert ein `PASS`
nur zusammen mit einem Stempel, der die Evidenz-Revision festhält, und einem
Kernabschlussbericht.

| Connector | Ausgewählte Integration | Ausgewählter HTTP/1.1-Kern | Erweiterter Katalog | Geltungsgrenze |
| --- | --- | --- | --- | --- |
| Apache | `native-httpd-module` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |
| NGINX | `native-nginx-http-module` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |
| HAProxy | `native-htx-filter` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |
| Envoy | `ext_proc` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |
| Traefik | `native-traefik-middleware` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |
| lighttpd | `patched-native-lighttpd` | NOT EXECUTED | NOT EXECUTED | Nur ausgewählter P1--P4-Kern |

Der ausgewählte Kern umfasst P1, P2, P3, P4-Regel 1100301, Safe-Late-Action,
First Byte vor EOS, keinen vollständigen Response-Puffer, Event-Privacy und
Cleanup. `make check-six-connector-core-completion` prüft die finalisierten
Artefakte eines neuen Laufs.

## Aktuelle technische Grenzen

- Die ausgewählte P4-Safe-Policy hält ein nach Commit angefordertes `deny` als
  tatsächliches `log_only` fest, mit sichtbarem HTTP 200, gesendeten
  Headern/Body und ohne Connection-Abort.
- Response-Body-Chunks werden inkrementell ingestiert; die ausgewählte
  Phase-4-Regel wird bei End of Stream ausgewertet. Das ist kein Claim über
  Entscheidungen pro Chunk.
- Strict-Post-Commit-Enforcement, HTTP/2, HTTP/3, Compression-Verarbeitung
  und der erweiterte Katalog bleiben getrennte Hardening- oder Evidence-Arbeit.
- Capability-Deklarationen bleiben im generierten
  [Connector-Capability-Katalog (historisch)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/generated/canonical/connector-capabilities.generated.de.md)
  maschinenlesbar. Sie werden nicht durch Statusprosa ersetzt.

## Aktuelle Sources of Truth

| Thema | Kanonische Quelle |
| --- | --- |
| Architektur-, Runtime-Root-, Transport- und Evidence-Audit | [Architektur- und Evidence-Audit](../audits/architecture-and-evidence.de.md) |
| Generierte Capability-Deklarationen | [Connector-Capability-Katalog (historisch)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/testing/generated/canonical/connector-capabilities.generated.de.md) |
| Connector-Konfigurationsoptionen | [Konfigurationsinventar](../connector-configuration-inventory.json) und die verlinkten Beispielreferenzen |

Historische Planung, Pre-Core-Snapshots und Connector-spezifische No-CRS-
Prosa-Snapshots wurden in diese aktuellen Quellen konsolidiert. Die Git-
Historie bewahrt ihre Chronologie, ohne konkurrierende aktuelle
Statusdokumente zu behalten.

## Bewusst nicht erhobene Claims

- Production-Readiness, Production-Hardening, Runtime-Sicherheit oder
  Sicherheitsverifikation;
- CRS-Verifikation, CRS-Vollständigkeit oder vollständige Full-Matrix-
  Verifikation;
- vollständige HTTP/2- oder HTTP/3-Verifikation; oder
- Strict-Post-Commit-Enforcement außerhalb des ausgewählten kompakten Kerns.
