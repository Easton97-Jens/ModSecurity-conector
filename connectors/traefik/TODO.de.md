# Traefik-Connector-TODO

**Sprache:** [English](TODO.md) | Deutsch

## Aktuelle Prüfung (15.12.2026)

Ausgewählte Kernroute: `native-traefik-middleware`. Die Prüfungsbasis ist Parent `506f8e06`
mit Framework `0bf377f8`. Der zentrale
[Readiness-Bericht](../../reports/current/readiness.de.md) ist die einzige
Quelle für das zuletzt validierte Kernergebnis. Ältere Smoke- und
Kompatibilitätsnotizen unten sind historische Teilnachweise.

Das gepinnte Framework enthält NGINX-PR #299 (Merge `adafdf0c`) mit
`h1-h2`-CI-Verdrahtung. Das Inventar umfasst 77 aktive Selektoren mit
100 Fällen sowie 1.156 zusätzliche Offline-Selektoren mit 2.644 Fällen.
Diese Katalogzahlen belegen keine Ausführung und keinen PASS.

Teststand (15.12.2026): Der echte H1-Basishostlauf `traefik-basic-short-r2`
auf gepinntem Framework `0bf377f8` bestand 2/2 Fälle (Allow HTTP 200,
Deny HTTP 403). Ein getrennter gepinnter H1-Spezialistenlauf bestand 4/4
Fälle; der H1-Lauf auf dem Framework-Kandidaten bestand 11/11 finalisierte
Ergebniszeilen. Diese Läufe überschneiden sich; ihre Zahlen dürfen nicht
addiert werden. Der fokussierte HTTP/2-Safe-Hostlauf bestand erneut 8/8
Fälle auf sauberen Parent-`506f8e06`-/Framework-Pin-`0bf377f8`-Quellen
mit nativem HTTP/2.0 und bestandenem Prozess-/Socket-Cleanup. Der frühere
H2-Lauf mit geändertem Quellbaum bleibt historisch; die Wiederholung
ergänzt keine neuen Fall-IDs. Die getrennte CRS-CI-Zelle bestand ihren
einen ausgewählten Fall
`crs_sqli_anomaly_block`. Ein früherer fokussierter nativer H1-Lauf lieferte
7/7 bestandene Host-Probe-Zeilen, aber der Upstream-Quellenvalidator wies
die neue Streaming-Rejection-Receipt-Form ab; dieser frühere Lauf hatte kein
bestandenes kanonisches Resultat. Der vollständige Kern,
Chunked-Phase-2-Deny mit backendseitig null Empfang sowie Dekompression
mit anschließender Response-Inspektion bleiben offen. Siehe den
[ausführlichen Traefik-Bericht](../../reports/testing/2026-12-15-traefik-native-test-results.de.md).

Status: minimal_runtime_smoke (nur forwardAuth-Request-Pfad)
Runtime-Status: connector-gap außerhalb des gezielten Request-Header-Nachweises
Aktueller kanonischer No-CRS-Status: siehe [Readiness](../../reports/current/readiness.de.md).
Metadata-Evidence-Zustände: `link_verified`, `minimal_runtime_smoke` und
`connector-gap`.

Der Standard-Kompatibilitätspfad bleibt `forwardAuth`. Das separate
Full-Lifecycle-Profil leitet `native-middleware` über
`full-lifecycle-traefik-native`, das das Go-Modul in einem gepinnten Traefik-
Local-Plugin-Host bereitstellt und eine private persistente UDS-
Common-/libmodsecurity-Engine auswählt. Seine gezielte Host-Evidence bleibt
nicht hochgestuft und kann für sich keine Lifecycle-Capability hochstufen.

Globale Gate-Definitionen sind in `docs/connectors/README.md` und
`docs/testing-and-evidence.md` zusammengefasst.

## Phase 0: Scaffold

- [x] Connector-Verzeichnis erstellt
- [x] README vorhanden
- [x] TODO vorhanden
- [x] Docs vorhanden
- [x] Harness-Contract dokumentiert
- [x] src-Platzhalter dokumentiert
- [x] kein lokaler Ordner `connectors/traefik/tests`

## Phase 1: Origin / Metadata

- [x] `ORIGIN.md` hinzugefügt
- [x] `SOURCE_MAP.json` hinzugefügt
- [x] `metadata.*` hinzugefügt
- [x] Upstream-Traefik-Quellcode dokumentiert
      (14.12.2026: Es wird kein Upstream-Traefik-Quellcode importiert; die
      native Middleware ist ein repo-eigenes Yaegi-kompatibles Go-Modul und
      der Engine-Service ist repo-eigenes C — dokumentiert in `ORIGIN.md`.)
- [x] Lizenz für eine Upstream-Traefik-Integration dokumentiert
      (14.12.2026: Da kein Upstream-Quellcode importiert wird, greift keine
      Upstream-Lizenz; die repo-eigenen Quellen tragen die Apache-2.0-Lizenz
      des Repositorys gemäß `ORIGIN.md`.)

## Phase 2: Build / lokaler Starter

- [x] Build-Starter-Ansatz dokumentiert
- [x] Metadata-Build-Starter-Befehl ausgeführt
- [x] Decision-Service-Starter implementiert
- [x] Decision-Service-Starter-Befehl ausgeführt
- [x] lokaler Decision-Service-Selbsttest ausgeführt
- [x] Connector-eigener forwardAuth-Service-Einstiegspunkt implementiert
- [x] C17-Compile-/Link-only-Connector-Build implementiert
- [x] libmodsecurity-Include-Pfade explizit bereitgestellt
- [x] libmodsecurity-Library-Pfade explizit bereitgestellt
- [x] Connector-Service-Artefaktpfad dokumentiert
- [x] Config-Check und Process-only-Start-Smoke vom Build getrennt
- [ ] Produktions-Traefik-Build-Logs dokumentiert

## Phase 3: Harness

- [x] gezielter Runtime-Smoke-Einstiegspunkt `make smoke-traefik` implementiert
- [x] Harness-Befehl dokumentiert
- [x] BLOCKED-Evidence-Pfad dokumentiert
- [x] Common-Smoke-Result-Writer statt Connector-lokalem JSON-Writer verwendet
- [x] Connector-lokales echtes Traefik -> forwardAuth -> Service-Harness
      implementiert
- [x] erlaubter Request liefert im gezielten nativen Runtime-Smoke HTTP 200
- [x] blockierter Request liefert durch forwardAuth regelgestütztes HTTP 403
- [x] native Go-Middleware-Source-/Build-Grundlage mit fokussierten lokalen
      Tests hinzugefügt
- [x] native Go-Middleware wird nur vom separaten Full-Lifecycle-Local-Plugin-
      Target ausgewählt und bleibt vom Standard-Phase-1-Runtime-Contract für
      forwardAuth ausgeschlossen
- [x] gepinnter Traefik-Local-Plugin-Host-Probe stellt das Modul bereit,
      bestätigt das Laden und routet einen Body-tragenden Request ohne
      Capability-Promotion
- [x] persistente lokale Common-/libmodsecurity-UDS-Engine-Bridge implementiert
      und gezielt auf echtem Host P1/P2/P3/P4-safe mit Evidence belegt, ohne
      hochgestuft zu werden

## Phase 4: No-CRS Runtime

- [ ] `make test-no-crs` für den Traefik-Scope ausgeführt
- [ ] PASS/FAIL/BLOCKED-Zählungen dokumentiert
- [x] Architekturgrenze in `capabilities.json` aufgezeichnet: Traefik 3.7
      puffert forwardAuth-P2, wenn `forwardBody: true` und ein endliches
      `maxBodySize` gesetzt sind. Der eingecheckte Pfad aktiviert beides mit
      4096 Bytes, verlangt `request_body_mode=buffered`, und das Start-Harness
      lehnt Templates ohne diese Einstellungen ab.
      `request_body_mode=none` bleibt ausschließlich für den Legacy-
      Kompatibilitätspfad ohne Request-Body erhalten und kann den ausgewählten
      gepufferten Pfad nicht beschreiben.
- [ ] Frische echte Host-Evidence für P2-Allow/Denial und Übergrößen promotet
      die konfigurierte P2-Fähigkeit.
      (Update 15.12.2026: Framework #298 gemergt - die with-CRS/no-MRTS-
      Traefik-Zelle stellt das private Hold-Verzeichnis bereit und übt den
      Hold aus; der wiederkehrende CI-Pfad deckt den Hold-Pfad ab. Frische
      eigenständige Host-Evidence mit Backend-Receipt bleibt das offene Tor.)
- [x] Upstream-Response-Headers und -Bodies für `forwardAuth` als
      `unsupported_by_host_model` aufgezeichnet.
- [ ] `make no-crs-baseline-traefik` erzeugt aktuelle kanonische Evidence.
- [ ] `make evidence-check-traefik` validiert das Ergebnis und verwendet den
      Legacy-Python-/Evaluator-Body-Probe nicht als native Service-Evidence.

## Phase 5: With-CRS Runtime

- [ ] `make test-with-crs` für den Traefik-Scope ausgeführt
- [ ] CRS-Loaded-/Effective-Evidence dokumentiert
- [ ] PASS/FAIL/BLOCKED-Zählungen dokumentiert

## Phase 6: Coverage Matrix

- [ ] Phase-1/2/3/4-Runtime-Status dokumentiert
- [ ] Negativ-/Pass-through-Status dokumentiert
- [ ] Audit-/Log-Evidence dokumentiert
- [ ] RESPONSE_BODY-Blockierung bewertet

## Phase 7: Promotion

- [ ] berechtigt für `adapter-owned`
- [ ] berechtigt für `runtime-smoke-verified`
- [ ] berechtigt für `crs-verified`
- [ ] berechtigt für eine Promotion über gezielten `minimal_runtime_smoke`
      hinaus
- [ ] Runtime-Evidence des aktuellen Commits stuft den Service-Source über
      `connector-gap` hinaus

## Kompatibilitäts- und native Phase-4-Grenze

Die Kompatibilitätsintegration `forwardAuth` wird vor dem Upstream-Handling
ausgeführt. Die folgenden Facetten sind daher für diesen Pfad
`unsupported_by_host_model`: `response_body_buffered`, `phase4`,
`phase4_rule_evaluation`, `phase4_pre_commit_deny`, `late_intervention`,
`late_intervention_log_only`, `late_intervention_abort` und
`late_intervention_status_metadata`.

- [x] Kompatibilitäts-Phase-4-Cases als `UNSUPPORTED`, nicht als
      `NOT EXECUTED` beibehalten, weil dieses Host-Modell die spätere
      Upstream-Response nicht empfangen kann.
- [x] Nativer UDS-Host-Probe zeichnet P4-safe-`log_only` nach Commit mit einer
      sichtbaren 200 auf; Strict-Late-Abort ist ausdrücklich `NOT EXECUTED`.
- [x] Nativer Safe-Probe erfordert einen HTTP/1.1-Same-Connection-Follow-up und
      schreibt nur ein diagnostisches, nicht hochstufendes Sidecar;
      unvollständige Host-Writes erzeugen kein synthetisches Response-EOS.
- [ ] Request-seitige 200/403, `forwardBody` oder einen Decision-Service-
      Selbsttest nicht als Response-Body-, Late-Action-, Original-Status-,
      Visible-Status- oder Connection-Abort-Evidence verwenden.
- [ ] Den nativen Hostpfad mit Cancellation-/Disconnect- und Strict-Abort-
      Evidence erweitern, bevor irgendeine Capability-Promotion erfolgt.
