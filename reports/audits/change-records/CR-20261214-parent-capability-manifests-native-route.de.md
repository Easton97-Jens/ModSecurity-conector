# Change Record: CR-20261214-parent-capability-manifests-native-route

**Sprache:** [English](CR-20261214-parent-capability-manifests-native-route.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-parent-capability-manifests-native-route |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `8dbd1357809661c1add93c89777a75a2721483c6` |

## Motivation und Problemstellung

Eine Repository-Auswertung fand, dass die drei Connector-Capability-Manifeste in ihrem Top-Level-Feld `integration_mode` die beibehaltene Kompatibilitätsroute nannten, während die ausgewählten Integrationen des Projekts die nativen Routen sind. Maßgeblich ist die Spalte „Selected integration" des Parent-Readiness-Berichts: HAProxy `native-htx-filter`, Envoy `ext_proc`, Traefik `native-traefik-middleware`. Derselbe Fehler erscheint in Manifest-Zeilen, deren Begründungstext die Kompatibilitätsroute als „the selected" (ausgewählte) Integration bezeichnet.

## Akzeptanzkriterien

1. Jedes der drei Manifeste trägt genau einen `integration_mode`-Wert, der zur ausgewählten nativen Route passt, so wie ihn der Readiness-Bericht, die Selected-Route-Tabelle des Common-Designs und das Schema-Token der eingepinnten Runtime-Observation für diesen Connector benennen.
2. Keine Manifest-Zeile und keine Behauptung beschreibt die Kompatibilitätsroute (HAProxy SPOE/SPOP, Envoy ext_authz, Traefik forwardAuth) als die ausgewählte Route.
3. Kein Capability-State, keine Evidence-Stage und kein Source-Contract-Eintrag ändert sich; kein Produktcode ändert sich; die unabhängige `phase4_pre_commit_deny`-Lücke im Manifest wird nicht berührt.
4. Der generierte Capability-Katalog wird ausschließlich über seinen Generator aktualisiert, und der Manifest-Validator läuft erfolgreich.

## Implementierungsentscheidung und Begründung

`integration_mode`-Werte: HAProxy `spoe-spop-agent` -> `native-htx-filter`; Envoy `http-ext-authz-service` -> `ext_proc`; Traefik `http-forwardauth-service` -> `native-traefik-middleware`. Diese Bezeichner sind die kanonischen Selected-Route-Tokens aus `reports/current/readiness.md` (Spalte Selected integration), der durch den Bilingual-Docs-Check bewachten Selected-Route-Tabelle des Common-Designs, der Identitätstabelle von `check-six-connector-core-completion` und den Token-Constraints des `runtime-observation.schema.json` (`haproxy-native-htx-filter`/`native-htx-filter`, `envoy-ext-proc-service`/`ext_proc`, `traefik-native-middleware`/`native-traefik-middleware`). Bei HAProxy meldet die rohe HTX-Event-Metadaten die kürzere Zeichenkette `native-htx`; das Manifest verwendet das kanonische Schema-Token `native-htx-filter`, das der Harness in Results und Decisions protokolliert.

Korrigierte Zeilen (nur Begründungstext; kein State geändert):

- HAProxy: `host_model_constraints` und Capability-Zeilen, die die Kompatibilitätskonfiguration „the selected SPOE/SPOP configuration/host path" nannten: `response_body_buffered`, `response_body_streaming`, `phase4`, `response_body_incremental_ingest`, `phase4_end_of_stream_evaluation`, `response_body_decompression` („the selected ..." -> „the checked-in ...").
- Envoy: Zeilen, die ext_authz „the selected ... integration/path/host model" nannten: `request_body_streaming`, `phase4_rule_evaluation`, `late_intervention_log_only`, `late_intervention_abort`, `late_intervention_status_metadata`, `request_body_incremental_ingest`, `content_type_scope` („the selected ..." -> „the ext_authz compatibility ...").
- Traefik: Zeilen, die forwardAuth „the selected ... integration/host model/path" nannten: `phase4_rule_evaluation`, `late_intervention_log_only`, `late_intervention_abort`, `late_intervention_status_metadata`, `content_type_scope` („the selected ..." -> „the forwardAuth compatibility ...").

## Geänderte Dateien

`connectors/haproxy/capabilities.json`, `connectors/envoy/capabilities.json`, `connectors/traefik/capabilities.json` sowie dieser EN/DE-Change-Record. Das generierte Capability-Katalog-Paar unter `docs/generated/` wurde über seinen Generator regeneriert und ist inhaltlich identisch mit den getrackten Dateien (es ist eine statische Capability-Contract-Vorlage und bettet keine zeilenweise Manifest-Inhalte ein).

## Ausgeführte Befehle

- `make capabilities-haproxy capabilities-envoy capabilities-traefik`: PASS; der No-CRS-Katalog-`select`-Schritt las jedes bearbeitete Manifest und erzeugte je Connector einen Capability-Plan.
- `connector_capabilities.py check` (Framework-Evidence-Collector): PASS, `ok connectors=6 capabilities=60`.
- `connector_capabilities.py generate --output-dir <Scratch-Verzeichnis außerhalb des Checkouts>`: PASS; der gerenderte aggregierte Katalog listet `Integration: native-htx-filter` (HAProxy), `ext_proc` (Envoy), `native-traefik-middleware` (Traefik).
- Der `generate-common-docs.py`-Generator für das `docs/generated`-Katalogpaar: PASS; `git status` zeigte keine Änderung am getrackten Paar.
- `make check-bilingual-docs`: PASS. `make check-doc-links`: PASS. `make check-common-sdk-contract`: PASS. `make check-connector-config-reference`: PASS. `make check-no-crs-doc-consistency`: PASS. `make check-remaining-connectors-common-adoption` und `make check-remaining-connectors-claim-policy`: PASS.
- `ci/tools/new-change-record.py create`: erzeugte dieses Record-Paar.

## Security-Auswirkung

Keine Änderung an Code, Konfiguration, Sicherheitsprüfungen oder Secret-Pfaden. Die Manifeste benennen jetzt die ausgewählte native Route und bezeichnen die Kompatibilitätsroute nicht mehr als ausgewählt; die Kompatibilitätsrouten bleiben explizit begrenzt und unpromotiert.

## Runtime-Evidence

Keine erzeugt und keine erforderlich: Diese Änderung ist ausschließlich deklarativer Manifest-Text. Kein Connector-Host-Lauf, kein kanonischer No-CRS-Lauf und keine Capability-State-Promotion wird behauptet. Alle Capability-States und Evidence-Stage-Status sind unverändert.

## Bekannte Einschränkungen

Die Capability-Zeilen beschreiben weiterhin den Implementierungsstand der Kompatibilitäts-/logischen Profile (States bleiben gemäß Umfang unverändert); eine spätere Änderung kann die zeilenweisen States für die nativen Routen neu ableiten. Der Event-Level-Bezeichner von HAProxy bleibt in rohen Event-Metadaten `native-htx`, während die kanonische Result-Identität `native-htx-filter` ist; dieser Record richtet das Manifest am kanonischen Token aus.

## Verbleibende Risiken

Leser müssen weiterhin die `logical_transaction_contract`-Objekte der Manifeste für die P1-P4-Vertragsbewertung der zusammengesetzten Kompatibilitätsprofile verwenden; diese Änderung verändert diese Objekte nicht.

## Nicht ausgeführte Prüfungen mit Begründung

- `make check-generated-report-layout`: FAIL, vorbestehend und umgebungsbedingt. Er meldet fehlende nicht getrackte Runtime-Manifeste (`reports/testing/generated/manifest/report-refresh-manifest.generated.json`, `verified-run-manifest.generated.json`), die nur ein verified Report-Lauf erzeugt; der identische Fehler wurde mit den unveränderten Manifesten reproduziert.
- `make check-protocol-evidence`: lokal blockiert; er benötigt `PROTOCOL_ARTIFACT_DIR` aus einem kanonischen Protokoll-Lauf.
- Die `check-no-crs-*`-Runtime-Evidence-Prüfungen (Result-Schema, Evidence-Completeness, Capability-Consistency, Claim-Policy, Artifact-Layout, Body-Payload-Absence, Status-Consistency, Protocol-Client): nicht ausgeführt; jede benötigt ein validiertes kanonisches No-CRS-Laufverzeichnis, das diese deklarative Änderung nicht erzeugt.
- Das vollständige `make lint`-Aggregat und SonarCloud: lokal nicht ausgeführt; CI führt sie im Pull Request aus.
- Die Security-Tools wurden in dieser Umgebung nur teilweise installiert (govulncheck und staticcheck durch eine Go-Toolchain-Versionsabweichung blockiert); keine Prüfung dieser Änderung hängt davon ab.

## Finaler Diff- und Review-Status

Uncommittete Arbeitskopienänderung zur Review; drei Manifeste plus dieses Record-Paar. Draft zur Review; dieser Lauf hat weder committet noch gepusht.
