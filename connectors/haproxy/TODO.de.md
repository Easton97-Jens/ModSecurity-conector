# HAProxy-Connector: Stand und offene Arbeit

**Sprache:** [English](TODO.md) | Deutsch

Status: nativer HAProxy-HTX-Filter, mit HTTP/1.1, HTTP/2 und HTTP/3 getestet

Die [README-Tabelle](../../README.de.md#was-jeder-connector-kann) vergleicht
alle vier Connectoren. Diese Seite beschreibt jede offene Aufgabe für HAProxy:
warum sie wichtig ist, wie weit sie ist, was zu tun ist und wann sie fertig
ist.

## Übersicht der offenen Arbeit

| Nr. | Aufgabe | Priorität |
| --- | --- | --- |
| 1 | [Den Companion-Pfad entfernen](#1-den-companion-pfad-entfernen) | Hoch |
| 2 | [Nachweislauf für HAProxy aufzeichnen](#2-nachweislauf-für-haproxy-aufzeichnen) | Hoch |
| 3 | [Regeln direkt in der HAProxy-Konfiguration erlauben](#3-regeln-direkt-in-der-haproxy-konfiguration-erlauben) | Mittel |
| 4 | [Den Live-Test in das Framework übernehmen](#4-den-live-test-in-das-framework-übernehmen) | Mittel |
| 5 | [Den HTTP/2-Abnahmelauf auf Anforderung reparieren](#5-den-http2-abnahmelauf-auf-anforderung-reparieren) | Mittel |
| 6 | [Lasttests durchführen](#6-lasttests-durchführen) | Mittel |
| 7 | [Fehlschlagende HAProxy-Testmodule reparieren oder entfernen](#7-fehlschlagende-haproxy-testmodule-reparieren-oder-entfernen) | Mittel |
| 8 | [Eine veraltete Capability-Begründung korrigieren](#8-eine-veraltete-capability-begründung-korrigieren) | Niedrig |
| 9 | [Capability-Flags für Audit-Log und Reload ergänzen](#9-capability-flags-für-audit-log-und-reload-ergänzen) | Niedrig |

## Erledigt

Am 25.12.2026 mit laufendem HAProxy 3.2.28 samt HTX-Overlay und libModSecurity
3.0.18 getestet. Alle genannten Prüfungen sind bestanden.

| Bereich | Was geprüft wurde |
| --- | --- |
| Phasen 1 bis 4 | 171 Prüfungen in jedem der Modi `safe`, `strict` und `off`: erlauben, mit `403` sperren und umleiten |
| Protokolle | HTTP/1.1 und HTTP/2, jeweils mit und ohne TLS, sowie HTTP/3 (216 Prüfungen mit HTTP/3) |
| Antwortgrößen | Antworten von 0 Byte bis 16 MB; bis 64 KiB sieht der Client immer die Entscheidung, darüber gilt der gewählte Modus |
| Anfrage-Bodys | `Content-Length` und Chunked, langsame Clients, Bodys über dem Limit, fehlerhafte Chunks und beide Header zugleich |
| Kompression durch den Host | 40 Prüfungen. Phase 4 sieht den unkomprimierten Text, wenn der Filter vor `filter compression` steht. |
| OWASP CRS 4.30.0 | 24 Prüfungen: normale Anfragen gehen durch, Angriffe werden gesperrt |
| Betrieb | 8 Prüfungen: Audit-Log, Reload unter Last ohne fehlgeschlagene Anfrage, Ablehnung einer fehlerhaften Regeldatei |
| Abgebrochene Clients | 400 an verschiedenen Stellen geschlossene Verbindungen: Der Host läuft weiter und gibt seine Deskriptoren frei |

Code und Build:

- [x] Das versionsgeprüfte HTX-Overlay und das libModSecurity-Binding sind der
  einzige Produktpfad im Host.
- [x] `haproxy -c` lädt die Regeldatei und meldet eine fehlerhafte Regel.

## Offene Aufgaben im Einzelnen

### 1. Den Companion-Pfad entfernen

**Warum:** Die Option `response-companion-socket` verbindet den Filter mit
einem externen Agenten. Diesen Agenten gibt es nicht mehr. Der Pfad ist daher
nicht nutzbar und verursacht nur Pflegeaufwand.

**Stand:** Auf einem eigenen Branch vorbereitet, aber nicht Teil dieser
Revision. Alle vier Connectoren wurden ohne diesen Code gebaut und getestet.

**Schritte:**

- [ ] Die Framework-Tests vom Companion-Pfad unabhängig machen.
- [ ] Die vier Optionen `response-companion-socket`, `-timeout-ms`, `-uid` und
  `-gid` entfernen.
- [ ] Den Transport- und Client-Code in `common/runtime/` und die drei
  Einstellungen `response_companion_*` entfernen.
- [ ] Die entfernten Einstellungen in der
  [Migrationsanleitung](../../docs/migration.de.md) nennen.
- [ ] Zuletzt die Companion-Tests aus dem Framework löschen.

**Dateien:** [`htx-overlay/`](htx-overlay/), [`src/`](src/),
[`common/runtime/`](../../common/runtime/)

**Erledigt, wenn:** Keine Produktdatei erwähnt den Companion mehr, HAProxy
lehnt die alten Optionen mit einer klaren Meldung ab, und alle vier Connectoren
bauen und bestehen den Live-Test.

### 2. Nachweislauf für HAProxy aufzeichnen

**Warum:** Die lokalen Live-Tests sind bestanden, lassen sich aber aus dem
Repository heraus nicht nachprüfen. Erst ein aufgezeichneter Lauf darf ein Flag
auf `verified` heben.

**Stand:** `make no-crs-baseline-haproxy` und `make evidence-check-haproxy`
sind für die aktuelle Revision **NOT EXECUTED** (nicht ausgeführt). Deshalb
steht in `capabilities.json` der Wert `implemented_not_asserted`.

**Schritte:**

- [ ] Host und libModSecurity 3.0.18 aus den festgelegten Quellen bauen, in
  einem sauberen Checkout der geprüften Revision.
- [ ] `make no-crs-baseline-haproxy` ausführen. Exit-Code 77 bedeutet, dass
  eine Voraussetzung fehlt; er zählt nicht als bestanden.
- [ ] `make evidence-check-haproxy` mit derselben Lauf-ID ausführen.
- [ ] Die Artefakte unter `EVIDENCE_ROOT` aufbewahren und die Lauf-ID im Change
  Record nennen.
- [ ] Nur die Flags auf `verified` setzen, deren Testfall in diesem Lauf
  bestanden wurde.

**Dateien:** [`capabilities.json`](capabilities.json); Framework:
`connector_suite/connector.mk`, `ci/checks/catalog/no_crs_baseline.py`

**Erledigt, wenn:** Beide Befehle enden für dieselbe Revision mit Exit-Code 0,
und jedes Flag mit `verified` nennt den Lauf.

### 3. Regeln direkt in der HAProxy-Konfiguration erlauben

**Warum:** Apache und NGINX nehmen eine Regel direkt in der Serverkonfiguration
an. HAProxy liest nur die Datei aus `rules-file`; selbst eine einzelne
Zusatzregel braucht deshalb eine Datei.

**Stand:** Nicht begonnen. Das Binding kann Regeltext schon laden; dem Filter
fehlt die Option dafür. Das Flag `config_inline_rules` steht auf
`not_implemented`.

**Schritte:**

- [ ] Eine Option wie `rules '<Regel>'` für die Filterzeile ergänzen und
  mehrfach erlauben.
- [ ] Die Reihenfolge festlegen und dokumentieren, wenn `rules-file` und
  `rules` zusammen gesetzt sind.
- [ ] Eine fehlerhafte Regel bei `haproxy -c` mit Datei und Zeile der
  Konfiguration melden.
- [ ] Anführungszeichen, Komma und `%` in einer Regel testen, weil HAProxy
  einige Zeichen besonders behandelt.
- [ ] Die [Beispielkonfiguration](../../examples/README.de.md) und das Flag
  aktualisieren.

**Dateien:**
[`htx-overlay/haproxy_modsecurity_htx_filter.c`](htx-overlay/haproxy_modsecurity_htx_filter.c),
[`src/haproxy_modsecurity_binding.c`](src/haproxy_modsecurity_binding.c)

**Erledigt, wenn:** Eine Regel in der Filterzeile sperrt im Live-Test eine
Anfrage, und eine fehlerhafte Regel stoppt `haproxy -c`.

### 4. Den Live-Test in das Framework übernehmen

**Warum:** Die 171 Prüfungen je Modus liefen mit einem lokalen Skript, das
nicht zum Repository gehört. Eine spätere Änderung kann dieses Verhalten
brechen, ohne dass ein Test fehlschlägt.

**Stand:** Nicht begonnen. Die Bereiche des Skripts stehen unter
[Erledigt](#erledigt).

**Schritte:**

- [ ] Die Prüfungen in Framework-Testfälle überführen, die alle vier
  Connectoren gemeinsam nutzen.
- [ ] Unterschiede der Hosts als Daten ausdrücken, zum Beispiel dass Apache
  kein HTTP/3 hat.
- [ ] Einen Runner ergänzen, der HAProxy mit einem Test-Backend in `safe`,
  `strict` und `off` startet.
- [ ] Ein Verhalten absichtlich brechen und prüfen, dass der Test dann
  fehlschlägt.

**Dateien:** Framework: `tests/cases/`,
`connector_suite/modsecurity_connector_ci/runtime/lifecycle/`

**Erledigt, wenn:** Ein Framework-Befehl wiederholt die Prüfungen, und sein
Ergebnis bleibt als Artefakt erhalten.

### 5. Den HTTP/2-Abnahmelauf auf Anforderung reparieren

**Warum:** Dieser Framework-Lauf prüft HTTP/2 Frame für Frame. Er startet
zurzeit nicht; ein Fehler in einzelnen Frames könnte daher unbemerkt bleiben.

**Stand:** Defekt. `haproxy_h2_acceptance.py` importiert zwei Hilfsfunktionen
aus dem Envoy-Adapter, der entfernt wurde.

**Schritte:**

- [ ] `load_json` und `read_text` in ein gemeinsames Framework-Modul
  verschieben.
- [ ] Das Build-Skript `prepare-haproxy-h2-test-build.py` an das heutige
  Overlay anpassen.
- [ ] Alle Szenarien ausführen, auch Multiplexing und einen Stream-Reset.

**Dateien:** Framework:
`connector_suite/adapters/haproxy/harness/haproxy_h2_acceptance.py`,
`ci/provisioning/prepare-haproxy-h2-test-build.py`

**Erledigt, wenn:** Der Lauf endet mit dem heutigen Overlay-Build mit Exit-Code
0.

### 6. Lasttests durchführen

**Warum:** Es ist nicht bekannt, wie viele parallele Anfragen der Connector
verarbeitet, wie viel Speicher er dabei braucht und wie viel Zeit die Regeln
kosten.

**Stand:** Es gibt nur einen kleinen Parallel-Test: 1200 Anfragen, 32
gleichzeitig (ein Lauf mit den Standardwerten für Threads). Er prüft die
Entscheidungen und misst keine Zeiten.

**Schritte:**

- [ ] Einen Lastgenerator wählen, der HTTP/1.1 und HTTP/2 kann, und seine
  Version festhalten.
- [ ] Drei Aufbauten messen: ohne Connector, mit wenigen Regeln und mit dem
  OWASP CRS.
- [ ] 100, 1000 und 5000 parallele Verbindungen mit kleinen und mit 64 KiB
  großen Antworten messen. Eine zurückgehaltene Antwort braucht bis zu 64 KiB
  Speicher, 1000 davon also etwa 64 MiB.
- [ ] Den Speicher mit `tune.bufsize 81920` messen. Dieser Wert gilt für jeden
  Verbindungspuffer, nicht nur für zurückgehaltene Antworten.
- [ ] Anfragen pro Sekunde, Latenz (50 %, 95 %, 99 %), Speicher, offene
  Deskriptoren und falsche Entscheidungen festhalten.

**Dateien:** Ergebnisse: [Betrieb und
Sicherheit](../../docs/operations-and-security.de.md)

**Erledigt, wenn:** Keine Anfrage bekommt eine falsche Entscheidung, Speicher
und Deskriptoren gehen nach der Last auf den Ausgangswert zurück, und die
Zahlen sind dokumentiert.

### 7. Fehlschlagende HAProxy-Testmodule reparieren oder entfernen

**Warum:** Viele dieser Module testen den externen SPOP-Agenten, den es nicht
mehr gibt. Sie verdecken die Fehlschläge, auf die es ankommt.

**Stand:** Im lokalen Lauf vom 25.12.2026 schlugen 29 von 50
On-Demand-Testmodulen mit HAProxy im Namen fehl. Das war schon vor den letzten
Connector-Änderungen so. Die CI führt sie nicht aus.

**Schritte:**

- [ ] Jedes Modul nach Ursache einordnen: Produkt entfernt, Quelltext geändert
  oder besondere Umgebung nötig.
- [ ] Die SPOP-Module löschen, zum Beispiel `test_haproxy_spop_h1_dispatch`,
  zusammen mit ihren Testdaten.
- [ ] Tests für vorhandenen Code an das heutige Verhalten anpassen, ohne sie
  abzuschwächen.
- [ ] Einen Test nur löschen, wenn sein Produkt nicht mehr existiert, und den
  Grund im Pull Request nennen.
- [ ] Module, die eine besondere Umgebung brauchen, mit einer klaren Meldung
  überspringen lassen.

**Dateien:** Framework:
`connector_suite/modsecurity_connector_tests/test_*haproxy*.py`

**Erledigt, wenn:** Jedes HAProxy-Modul besteht oder wird mit Begründung
übersprungen.

### 8. Eine veraltete Capability-Begründung korrigieren

**Warum:** Die Begründung von `content_type_scope` beschreibt noch einen
experimentellen Zweig für Antwort-Stichproben. Phase 4 arbeitet inzwischen
anders.

**Stand:** Nicht begonnen.

**Schritte:**

- [ ] `SecResponseBodyMimeType` mit einem gelisteten und einem nicht gelisteten
  Inhaltstyp testen.
- [ ] Zustand und Begründung nach dem Ergebnis setzen.

**Dateien:** [`capabilities.json`](capabilities.json)

**Erledigt, wenn:** Zustand und Begründung beschreiben den heutigen Filter.

### 9. Capability-Flags für Audit-Log und Reload ergänzen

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
| Regeln von einer URL laden | Aus Sicherheitsgründen abgeschaltet: Eine geänderte entfernte Datei würde die Regeln ungeprüft ändern. | `config_remote_rules` |
| Eine eigene Aktion `drop` | Der Connector hat keine eigene Aktion, die die Verbindung ohne Antwort schließt. | `drop` |
| Eine vom Backend komprimierte Antwort entpacken | Regeln sehen nur die komprimierten Bytes. Stattdessen `Accept-Encoding` aus der Anfrage an das Backend entfernen. | `response_body_decompression` |
| HTTP/2 oder HTTP/3 zum Backend | Nicht gebaut und nicht getestet. Der Connector prüft die Client-Seite. | `http2_upstream`, `http3_upstream` |
