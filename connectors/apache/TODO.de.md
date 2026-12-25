# Apache-Connector: Stand und offene Arbeit

**Sprache:** [English](TODO.md) | Deutsch

Status: natives Apache-Modul, mit HTTP/1.1 und HTTP/2 getestet

Die [README-Tabelle](../../README.de.md#was-jeder-connector-kann) vergleicht
alle vier Connectoren. Diese Seite beschreibt jede offene Aufgabe für Apache:
warum sie wichtig ist, wie weit sie ist, was zu tun ist und wann sie fertig
ist.

## Übersicht der offenen Arbeit

| Nr. | Aufgabe | Priorität |
| --- | --- | --- |
| 1 | [Den Anfrage-Body bis zur Phase-2-Entscheidung zurückhalten](#1-den-anfrage-body-bis-zur-phase-2-entscheidung-zurückhalten) | Hoch |
| 2 | [Nachweislauf für Apache aufzeichnen](#2-nachweislauf-für-apache-aufzeichnen) | Hoch |
| 3 | [Den Live-Test in das Framework übernehmen](#3-den-live-test-in-das-framework-übernehmen) | Mittel |
| 4 | [Lasttests durchführen](#4-lasttests-durchführen) | Mittel |
| 5 | [Fehlschlagende Apache-Testmodule reparieren oder entfernen](#5-fehlschlagende-apache-testmodule-reparieren-oder-entfernen) | Mittel |
| 6 | [Capability-Flags für Audit-Log und Reload ergänzen](#6-capability-flags-für-audit-log-und-reload-ergänzen) | Niedrig |

## Erledigt

Am 25.12.2026 mit laufendem Apache 2.4.72 und libModSecurity 3.0.18 getestet.
Alle genannten Prüfungen sind bestanden.

| Bereich | Was geprüft wurde |
| --- | --- |
| Phasen 1 bis 4 | 237 Prüfungen in jedem der Modi `safe`, `strict` und `off`: erlauben, mit `403` sperren und umleiten |
| Protokolle | HTTP/1.1 und HTTP/2, jeweils mit und ohne TLS |
| Antwortgrößen | Antworten von 0 Byte bis 16 MB; bis 64 KiB sieht der Client immer die Entscheidung, darüber gilt der gewählte Modus |
| Anfrage-Bodys | `Content-Length` und Chunked, langsame Clients, Bodys über dem Limit, fehlerhafte Chunks und beide Header zugleich |
| Kompression durch den Host | 63 Prüfungen. Phase 4 sieht den unkomprimierten Text, auch wenn `mod_deflate` die Antwort komprimiert. |
| OWASP CRS 4.30.0 | 24 Prüfungen: normale Anfragen gehen durch, Angriffe werden gesperrt |
| Betrieb | 8 Prüfungen: Audit-Log, Reload unter Last ohne fehlgeschlagene Anfrage, Ablehnung einer fehlerhaften Regeldatei |
| Abgebrochene Clients | 400 an verschiedenen Stellen geschlossene Verbindungen: Der Host läuft weiter und gibt seine Deskriptoren frei |

Code und Build:

- [x] Der Autotools/APXS-Build funktioniert mit den
  Apache-Entwicklungswerkzeugen.
- [x] Lizenz des übernommenen Codes: Apache-2.0, je Datei in
  [ORIGIN.de.md](ORIGIN.de.md) und `SOURCE_MAP.json` festgehalten. Jede weitere
  Übernahme prüfen.

## Offene Aufgaben im Einzelnen

### 1. Den Anfrage-Body bis zur Phase-2-Entscheidung zurückhalten

**Warum:** Apache leitet Teile des Bodys weiter, während es ihn noch liest. Das
Backend kann deshalb den Anfang einer Anfrage bekommen, die Phase 2 später
sperrt. Die anderen drei Connectoren können das verhindern.

**Stand:** Auf einem eigenen Branch umgesetzt und getestet, aber nicht Teil
dieser Revision. Ein eigener Pull Request folgt. Die erste Idee beschreibt die
[Entwurfsnotiz](../../docs/connectors/apache-phase-gate-plan.de.md).

**Schritte:**

- [ ] Den vollständigen Body lesen, bevor der Handler läuft: bis 64 KiB im
  Speicher, darüber in einer temporären Datei.
- [ ] Einen Body über `LimitRequestBody` mit `413` beantworten.
- [ ] Phase 2 genau einmal abschließen und den Body erst nach der Freigabe
  weitergeben.
- [ ] Einen Framework-Test mit langsamem Client ergänzen, der prüft, was das
  Backend bekommen hat.
- [ ] Die README-Tabelle für Apache von „Nein, geplant“ auf „Ja“ ändern.

**Dateien:** [`src/mod_security3.c`](src/mod_security3.c),
[`src/msc_filters.c`](src/msc_filters.c), neue Datei für das Zurückhalten

**Erledigt, wenn:** Eine von Phase 2 gesperrte Anfrage erreicht das Backend
nie, mit `Content-Length` und mit Chunked-Kodierung, über HTTP/1.1 und HTTP/2.
Ein erlaubter Body kommt unverändert an.

### 2. Nachweislauf für Apache aufzeichnen

**Warum:** Die lokalen Live-Tests sind bestanden, lassen sich aber aus dem
Repository heraus nicht nachprüfen. Erst ein aufgezeichneter Lauf darf ein Flag
auf `verified` heben.

**Stand:** `make no-crs-baseline-apache` und `make evidence-check-apache` sind
für die aktuelle Revision **NOT EXECUTED** (nicht ausgeführt). Deshalb steht in
`capabilities.json` der Wert `implemented_not_asserted`.

**Schritte:**

- [ ] Host und libModSecurity 3.0.18 aus den festgelegten Quellen bauen, in
  einem sauberen Checkout der geprüften Revision.
- [ ] `make no-crs-baseline-apache` ausführen. Exit-Code 77 bedeutet, dass eine
  Voraussetzung fehlt; er zählt nicht als bestanden.
- [ ] `make evidence-check-apache` mit derselben Lauf-ID ausführen.
- [ ] Die Artefakte unter `EVIDENCE_ROOT` aufbewahren und die Lauf-ID im Change
  Record nennen.
- [ ] Nur die Flags auf `verified` setzen, deren Testfall in diesem Lauf
  bestanden wurde.

**Dateien:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Erledigt, wenn:** Beide Befehle enden für dieselbe Revision mit Exit-Code 0,
und jedes Flag mit `verified` nennt den Lauf.

### 3. Den Live-Test in das Framework übernehmen

**Warum:** Die 237 Prüfungen je Modus liefen mit einem lokalen Skript, das
nicht zum Repository gehört. Eine spätere Änderung kann dieses Verhalten
brechen, ohne dass ein Test fehlschlägt.

**Stand:** Nicht begonnen. Die Bereiche des Skripts stehen unter
[Erledigt](#erledigt).

**Schritte:**

- [ ] Die Prüfungen in Framework-Testfälle überführen, die alle vier
  Connectoren gemeinsam nutzen.
- [ ] Unterschiede der Hosts als Daten ausdrücken, zum Beispiel dass Apache
  kein HTTP/3 hat.
- [ ] Einen Runner ergänzen, der Apache mit einem Test-Backend in `safe`,
  `strict` und `off` startet.
- [ ] Ein Verhalten absichtlich brechen und prüfen, dass der Test dann
  fehlschlägt.

**Dateien:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Erledigt, wenn:** Ein Framework-Befehl wiederholt die Prüfungen, und sein
Ergebnis bleibt als Artefakt erhalten.

### 4. Lasttests durchführen

**Warum:** Es ist nicht bekannt, wie viele parallele Anfragen der Connector
verarbeitet, wie viel Speicher er dabei braucht und wie viel Zeit die Regeln
kosten.

**Stand:** Es gibt nur einen kleinen Parallel-Test: 1200 Anfragen, 32
gleichzeitig (ein Lauf mit dem Event-MPM). Er prüft die Entscheidungen und
misst keine Zeiten.

**Schritte:**

- [ ] Einen Lastgenerator wählen, der HTTP/1.1 und HTTP/2 kann, und seine
  Version festhalten.
- [ ] Drei Aufbauten messen: ohne Connector, mit wenigen Regeln und mit dem
  OWASP CRS.
- [ ] 100, 1000 und 5000 parallele Verbindungen mit kleinen und mit 64 KiB
  großen Antworten messen. Eine zurückgehaltene Antwort braucht bis zu 64 KiB
  Speicher, 1000 davon also etwa 64 MiB.
- [ ] Mit den MPMs `event`, `worker` und `prefork` messen. Bisher ist nur
  `event` getestet.
- [ ] Anfragen pro Sekunde, Latenz (50 %, 95 %, 99 %), Speicher, offene
  Deskriptoren und falsche Entscheidungen festhalten.

**Dateien:** Ergebnisse: [Betrieb und
Sicherheit](../../docs/operations-and-security.de.md)

**Erledigt, wenn:** Keine Anfrage bekommt eine falsche Entscheidung, Speicher
und Deskriptoren gehen nach der Last auf den Ausgangswert zurück, und die
Zahlen sind dokumentiert.

### 5. Fehlschlagende Apache-Testmodule reparieren oder entfernen

**Warum:** Viele dieser Module gehören zu einem früheren Abnahmelauf (`i12`).
Ein fehlschlagender Test, den niemand beachtet, verdeckt echte Fehler.

**Stand:** Im lokalen Lauf vom 25.12.2026 schlugen 17 von 61
On-Demand-Testmodulen mit Apache im Namen fehl. Das war schon vor den letzten
Connector-Änderungen so. Die CI führt sie nicht aus.

**Schritte:**

- [ ] Jedes Modul nach Ursache einordnen: Produkt entfernt, Quelltext geändert
  oder besondere Umgebung nötig.
- [ ] Mit `test_apache_common_adoption` und `test_apache_process_guard`
  beginnen, weil sie vorhandenen Code prüfen.
- [ ] Den HTTP/2-Abnahmelauf reparieren, der nur auf Anforderung startet.
- [ ] Tests für vorhandenen Code an das heutige Verhalten anpassen, ohne sie
  abzuschwächen.
- [ ] Einen Test nur löschen, wenn sein Produkt nicht mehr existiert, und den
  Grund im Pull Request nennen.
- [ ] Module, die eine besondere Umgebung brauchen, mit einer klaren Meldung
  überspringen lassen.

**Dateien:** Framework:
`connector_suite/modsecurity_connector_tests/test_*apache*.py`

**Erledigt, wenn:** Jedes Apache-Modul besteht oder wird mit Begründung
übersprungen.

### 6. Capability-Flags für Audit-Log und Reload ergänzen

**Warum:** Beides funktioniert im Live-Test. `capabilities.json` kann das aber
nicht ausdrücken, weil es dafür kein Flag gibt.

**Stand:** Nicht begonnen. Die Liste der erlaubten Flags gehört dem Framework;
deshalb kommt die Framework-Änderung zuerst.

**Schritte:**

- [ ] Zwei Flags in das Schema und die Katalogprüfung des Frameworks aufnehmen,
  zum Beispiel `audit_log` und `config_reload`.
- [ ] Je Flag einen Testfall ergänzen: einen Audit-Eintrag mit der Regel-ID und
  einen Reload unter Last ohne fehlgeschlagene Anfrage.
- [ ] Das Framework-Submodul über den Workflow `Update submodules`
  aktualisieren.
- [ ] Beide Flags in der `capabilities.json` aller vier Connectoren eintragen.

**Dateien:** [`capabilities.json`](capabilities.json); Framework:
`tests/schemas/no-crs-baseline/capability-manifest.schema.json`,
`tests/cases/no-crs-baseline/catalog.json`,
`ci/checks/catalog/no_crs_baseline.py`

**Erledigt, wenn:** Die Manifest-Prüfung akzeptiert beide Flags, und alle vier
Connectoren deklarieren sie.

## Nicht geplant

Diese Punkte sind bekannte Grenzen und keine offenen Aufgaben. Die letzte
Spalte nennt das Flag in `capabilities.json`.

| Punkt | Grund | Flag |
| --- | --- | --- |
| HTTP/3 zum Client | Apache selbst hat kein HTTP/3. Der Connector kann es nicht ergänzen. | `http3_downstream` und die übrigen `http3_*`-Flags |
| Regeln von einer URL laden | Aus Sicherheitsgründen abgeschaltet: Eine geänderte entfernte Datei würde die Regeln ungeprüft ändern. | `config_remote_rules` |
| Eine eigene Aktion `drop` | Der Connector hat keine eigene Aktion, die die Verbindung ohne Antwort schließt. | `drop` |
| Eine vom Backend komprimierte Antwort entpacken | Regeln sehen nur die komprimierten Bytes. Stattdessen `Accept-Encoding` aus der Anfrage an das Backend entfernen. | `response_body_decompression` |
| HTTP/2 oder HTTP/3 zum Backend | Nicht gebaut und nicht getestet. Der Connector prüft die Client-Seite. | `http2_upstream`, `http3_upstream` |
