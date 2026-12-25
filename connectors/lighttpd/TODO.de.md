# lighttpd-Connector: Stand und offene Arbeit

**Sprache:** [English](TODO.md) | Deutsch

Status: natives lighttpd-Modul für einen gepatchten Host, mit HTTP/1.1 und HTTP/2 getestet

Die [README-Tabelle](../../README.de.md#was-jeder-connector-kann) vergleicht
alle vier Connectoren. Diese Seite beschreibt jede offene Aufgabe für lighttpd:
warum sie wichtig ist, wie weit sie ist, was zu tun ist und wann sie fertig
ist.

## Übersicht der offenen Arbeit

| Nr. | Aufgabe | Priorität |
| --- | --- | --- |
| 1 | [Nachweislauf für lighttpd aufzeichnen](#1-nachweislauf-für-lighttpd-aufzeichnen) | Hoch |
| 2 | [Den Live-Test in das Framework übernehmen](#2-den-live-test-in-das-framework-übernehmen) | Mittel |
| 3 | [Veraltete Capability-Einträge korrigieren](#3-veraltete-capability-einträge-korrigieren) | Mittel |
| 4 | [Lasttests durchführen](#4-lasttests-durchführen) | Mittel |
| 5 | [Fehlschlagende lighttpd-Testmodule reparieren oder entfernen](#5-fehlschlagende-lighttpd-testmodule-reparieren-oder-entfernen) | Mittel |
| 6 | [Capability-Flags für Audit-Log und Reload ergänzen](#6-capability-flags-für-audit-log-und-reload-ergänzen) | Niedrig |

## Erledigt

Am 25.12.2026 mit laufendem lighttpd 1.4.85 samt Connector-Patches und
libModSecurity 3.0.18 getestet. Alle genannten Prüfungen sind bestanden.
Ausnahme: Größere Backend-Antworten bleiben unkomprimiert, wie die Tabelle
erklärt.

| Bereich | Was geprüft wurde |
| --- | --- |
| Phasen 1 bis 4 | 227 Prüfungen in jedem der Modi `safe`, `strict` und `off`: erlauben, mit `403` sperren und umleiten |
| Protokolle | HTTP/1.1 und HTTP/2, jeweils mit und ohne TLS |
| Antwortgrößen | Antworten von 0 Byte bis 16 MB; bis 64 KiB sieht der Client immer die Entscheidung, darüber gilt der gewählte Modus |
| Anfrage-Bodys | `Content-Length` und Chunked, langsame Clients, Bodys über dem Limit, fehlerhafte Chunks und beide Header zugleich |
| Kompression durch den Host | Inhalt und Entscheidungen stimmen. lighttpd komprimiert nur eine Antwort, die schon vollständig vorliegt. Eine Backend-Antwort über 64 KiB kann daher unkomprimiert beim Client ankommen. |
| OWASP CRS 4.30.0 | 24 Prüfungen: normale Anfragen gehen durch, Angriffe werden gesperrt |
| Betrieb | 7 Prüfungen: Audit-Log, Reload unter Last ohne fehlgeschlagene Anfrage, Ablehnung einer fehlerhaften Regeldatei |
| Abgebrochene Clients | 400 an verschiedenen Stellen geschlossene Verbindungen: Der Host läuft weiter und gibt seine Deskriptoren frei |

Code und Build:

- [x] Der gepatchte Host und das native Modul werden zusammen gebaut und auf
  passende Versionen geprüft.
- [x] Der Build kann `mod_openssl` für HTTP/2 über TLS enthalten
  (`LIGHTTPD_PATCHED_OPENSSL=1`).

## Offene Aufgaben im Einzelnen

### 1. Nachweislauf für lighttpd aufzeichnen

**Warum:** Die lokalen Live-Tests sind bestanden, lassen sich aber aus dem
Repository heraus nicht nachprüfen. Erst ein aufgezeichneter Lauf darf ein Flag
auf `verified` heben.

**Stand:** `make no-crs-baseline-lighttpd` und `make evidence-check-lighttpd`
sind für die aktuelle Revision **NOT EXECUTED** (nicht ausgeführt). Deshalb
steht in `capabilities.json` der Wert `implemented_not_asserted`.

**Schritte:**

- [ ] Host und libModSecurity 3.0.18 aus den festgelegten Quellen bauen, in
  einem sauberen Checkout der geprüften Revision.
- [ ] `make no-crs-baseline-lighttpd` ausführen. Exit-Code 77 bedeutet, dass
  eine Voraussetzung fehlt; er zählt nicht als bestanden.
- [ ] `make evidence-check-lighttpd` mit derselben Lauf-ID ausführen.
- [ ] Die Artefakte unter `EVIDENCE_ROOT` aufbewahren und die Lauf-ID im Change
  Record nennen.
- [ ] Nur die Flags auf `verified` setzen, deren Testfall in diesem Lauf
  bestanden wurde.

**Dateien:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Erledigt, wenn:** Beide Befehle enden für dieselbe Revision mit Exit-Code 0,
und jedes Flag mit `verified` nennt den Lauf.

### 2. Den Live-Test in das Framework übernehmen

**Warum:** Die 227 Prüfungen je Modus liefen mit einem lokalen Skript, das
nicht zum Repository gehört. Eine spätere Änderung kann dieses Verhalten
brechen, ohne dass ein Test fehlschlägt.

**Stand:** Nicht begonnen. Die Bereiche des Skripts stehen unter
[Erledigt](#erledigt).

**Schritte:**

- [ ] Die Prüfungen in Framework-Testfälle überführen, die alle vier
  Connectoren gemeinsam nutzen.
- [ ] Unterschiede der Hosts als Daten ausdrücken, zum Beispiel dass Apache
  kein HTTP/3 hat.
- [ ] Einen Runner ergänzen, der lighttpd mit einem Test-Backend in `safe`,
  `strict` und `off` startet.
- [ ] Ein Verhalten absichtlich brechen und prüfen, dass der Test dann
  fehlschlägt.

**Dateien:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Erledigt, wenn:** Ein Framework-Befehl wiederholt die Prüfungen, und sein
Ergebnis bleibt als Artefakt erhalten.

### 3. Veraltete Capability-Einträge korrigieren

**Warum:** Einige Einträge in `capabilities.json` beschreiben ein früheres
Modul. Wer sie liest, könnte glauben, der Connector prüfe keine Antwort-Bodys.

**Stand:** Nicht begonnen. Bekanntes Beispiel: Laut der Begründung von
`response_body_buffered` verlangt das Modul `response_body_mode=none`. Das
Modul akzeptiert `none` und `streaming`.

**Schritte:**

- [ ] `response_body_buffered`, `request_body_streaming`,
  `request_body_limits`, `content_type_scope`,
  `protocol_first_byte_before_response_end` und
  `protocol_no_full_response_buffering` prüfen.
- [ ] Jedes Verhalten am laufenden Host testen, bevor sich der Eintrag ändert.
- [ ] Die Formulierung mit den anderen drei Connectoren abgleichen, damit
  gleiches Verhalten auch gleich beschrieben ist.

**Dateien:** [`capabilities.json`](capabilities.json),
[`module/mod_msconnector.c`](module/mod_msconnector.c)

**Erledigt, wenn:** Jeder Eintrag passt zum Modul, und die Manifest-Prüfung des
Frameworks besteht.

### 4. Lasttests durchführen

**Warum:** Es ist nicht bekannt, wie viele parallele Anfragen der Connector
verarbeitet, wie viel Speicher er dabei braucht und wie viel Zeit die Regeln
kosten.

**Stand:** Es gibt nur einen kleinen Parallel-Test: 1200 Anfragen, 32
gleichzeitig (ein Lauf mit einem Serverprozess). Er prüft die Entscheidungen
und misst keine Zeiten.

**Schritte:**

- [ ] Einen Lastgenerator wählen, der HTTP/1.1 und HTTP/2 kann, und seine
  Version festhalten.
- [ ] Drei Aufbauten messen: ohne Connector, mit wenigen Regeln und mit dem
  OWASP CRS.
- [ ] 100, 1000 und 5000 parallele Verbindungen mit kleinen und mit 64 KiB
  großen Antworten messen. Eine zurückgehaltene Antwort braucht bis zu 64 KiB
  Speicher, 1000 davon also etwa 64 MiB.
- [ ] Mit einem Serverprozess und mit `server.max-worker` messen. Regeln laufen
  in der Ereignisschleife; eine langsame Regel bremst daher alle Verbindungen
  dieses Prozesses.
- [ ] Anfragen pro Sekunde, Latenz (50 %, 95 %, 99 %), Speicher, offene
  Deskriptoren und falsche Entscheidungen festhalten.

**Dateien:** Ergebnisse: [Betrieb und
Sicherheit](../../docs/operations-and-security.de.md)

**Erledigt, wenn:** Keine Anfrage bekommt eine falsche Entscheidung, Speicher
und Deskriptoren gehen nach der Last auf den Ausgangswert zurück, und die
Zahlen sind dokumentiert.

### 5. Fehlschlagende lighttpd-Testmodule reparieren oder entfernen

**Warum:** Die meisten dieser Module testen den eigenen Prozess für ein
ungepatchtes lighttpd, den es nicht mehr gibt.

**Stand:** Im lokalen Lauf vom 25.12.2026 schlugen 9 von 20
On-Demand-Testmodulen mit lighttpd im Namen fehl. Das war schon vor den letzten
Connector-Änderungen so. Die CI führt sie nicht aus.

**Schritte:**

- [ ] Jedes Modul nach Ursache einordnen: Produkt entfernt, Quelltext geändert
  oder besondere Umgebung nötig.
- [ ] Die Module für den ungepatchten Host löschen, zum Beispiel
  `test_lighttpd_i12_stock_capture`.
- [ ] `test_lighttpd_i10_adapter_errors` aufteilen: Vier seiner Tests lesen den
  entfernten Prozess, die übrigen gelten weiter.
- [ ] Tests für vorhandenen Code an das heutige Verhalten anpassen, ohne sie
  abzuschwächen.
- [ ] Einen Test nur löschen, wenn sein Produkt nicht mehr existiert, und den
  Grund im Pull Request nennen.
- [ ] Module, die eine besondere Umgebung brauchen, mit einer klaren Meldung
  überspringen lassen.

**Dateien:** Framework:
`connector_suite/modsecurity_connector_tests/test_*lighttpd*.py`

**Erledigt, wenn:** Jedes lighttpd-Modul besteht oder wird mit Begründung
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
| HTTP/3 zum Client | lighttpd selbst hat kein HTTP/3. Der Connector kann es nicht ergänzen. | `http3_downstream` und die übrigen `http3_*`-Flags |
| Regeln von einer URL laden | Aus Sicherheitsgründen abgeschaltet: Eine geänderte entfernte Datei würde die Regeln ungeprüft ändern. | `config_remote_rules` |
| Eine eigene Aktion `drop` | Der Connector hat keine eigene Aktion, die die Verbindung ohne Antwort schließt. | `drop` |
| Eine vom Backend komprimierte Antwort entpacken | Regeln sehen nur die komprimierten Bytes. Stattdessen `Accept-Encoding` aus der Anfrage an das Backend entfernen. | `response_body_decompression` |
| HTTP/2 oder HTTP/3 zum Backend | Nicht gebaut und nicht getestet. Der Connector prüft die Client-Seite. | `http2_upstream`, `http3_upstream` |
| Ein ungepatchtes lighttpd | Der Host hat keinen Hook für Anfrage- und Antwort-Bodys. Der Connector braucht seinen eigenen Patch. | keins |

Die Bezeichnungen `link_verified`, `minimal_runtime_smoke` und
`partial_runtime_path` in `metadata.c` beschreiben den Build. Sie sind kein
Ergebnis eines kanonischen Laufs.
