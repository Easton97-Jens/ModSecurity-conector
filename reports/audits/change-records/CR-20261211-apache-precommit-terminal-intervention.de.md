# Change Record: CR-20261211-apache-precommit-terminal-intervention

**Sprache:** [English](CR-20261211-apache-precommit-terminal-intervention.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-apache-precommit-terminal-intervention |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `5e9d8589cc3d306d2bd041908ea66157f70e45d0` |

## Motivation und Problemstellung

Ein Aufruf des Apache-Ausgabefilters kann die letzten Antwortdaten und EOS enthalten, bevor eine Antwort festgeschrieben wurde. Werden diese Daten vor der abschließenden Entscheidung in Phase 4 freigegeben, wird aus einer möglichen Intervention vor dem Commit eine späte Entscheidung. Auch ein tatsächlich leerer Produzentenaufruf zum Herstellen von Phase 3 darf vor der terminalen Entscheidung keine Antwortgrenze in nachgelagerten Filtern erzeugen. Diese Fälle betreffen die noch offene H2-ErrorDocument-Regression.

## Akzeptanzkriterien

Phase 4 vor der Freigabe einer terminalen Brigade auswerten, wenn die Antwort noch nicht festgeschrieben ist. Einen tatsächlich leeren Phase-3-Aufruf ohne Weitergabe an nachgelagerte Filter konsumieren. Progressive Ausgabe, First-Byte-Verhalten und bestehende Safe-/Strict-Aktionen für bereits festgeschriebene Antworten erhalten. Die vorgeschriebenen Apache-Suiten, H1, H2, alle vier Zusatzgruppen, den unabhängigen Schlussaudit und die H2-ErrorDocument-Regression mit ihren ursprünglichen Kriterien vollständig bestehen. Die Auslieferung verlangt abgeschlossene Analysen für die tatsächlichen PR-Heads mit null neuen SonarQube-Cloud-Issues und bestandenem Quality Gate sowie die anschließende Prüfung der integrierten Master-Revisionen und die Bereinigung.

## Implementierungsentscheidung und Begründung

Nach Vorbereitung und Normalisierung der aktuellen Brigade gibt `output_filter` für eine tatsächlich leere Brigade `APR_SUCCESS` zurück. Eine nichtterminale Brigade wird sofort freigegeben. Ist EOS vorhanden und `apache_phase4_response_committed` falsch, ruft der Filter `apache_output_filter_finish_response` für die gesamte aktuelle Brigade auf, bevor Daten weitergegeben werden. Der bereits festgeschriebene terminale Pfad behält seine bestehende Folge aus Aufteilung, Freigabe und Finalisierung. Die Entscheidung verwendet die im aktuellen Aufruf bereits vorhandene Brigade; Antwortdaten werden nicht über mehrere Ausgabefilteraufrufe hinweg zurückgehalten.

Das englische/deutsche Apache-README-Paar beschreibt dieses Verhalten terminaler Brigaden. Die Apache-Capability-Beschreibungen unterscheiden die aktuelle EOS-Brigade vor dem Commit vom terminalen Fragment nach dem Commit, ohne Capability-Status oder Evidenzanforderungen zu ändern. Das Konfigurationsreferenzpaar und das Konfigurationsinventar wurden über ihren Quellgenerator neu erzeugt. Die abhängige Framework-Änderung liefert den benannten Produzentenpfad vor dem Commit und erhält die Kontrollen für progressive Produzenten sowie die bestehenden ErrorDocument-Prüfungen.

## Geänderte Dateien

`connectors/apache/src/msc_filters.c`, `connectors/apache/capabilities.json`, `examples/apache/README.md`, `examples/apache/README.de.md`, `examples/apache/configuration-reference.md`, `examples/apache/configuration-reference.de.md`, `reports/connector-configuration-inventory.json` und dieses englische/deutsche Change-Record-Paar. Die Framework-Auslieferung und der gesonderte Parent-PR zur Submodulaktualisierung behalten ihre eigenen Repository- und Auslieferungsgrenzen.

## Ausgeführte Befehle

Der Koordinator beobachtete den erfolgreichen Abschluss folgender Parent-Befehle gegen die Arbeitsverzeichnisse des Auftrags:

- `make check-active-inventory`
- `make check-connector-config-reference`
- `make check-bilingual-docs`
- `make check-apache-common-adoption`
- `make check-apache-c-standard-wiring`
- `make check-apache-c-standards`
- `make check-apache-intervention-cleanup`
- `make check-apache-native-response-limit`
- `make check-apache-event-sink`
- `make check-apache-request-transaction-cleanup`
- `make check-apache-ruleset-cleanup`

Bedarfsgesteuerte Prüfungen verwendeten `ON_DEMAND_TESTS=1`. Diese Ergebnisse qualifizieren die geprüften Schichten der aktuellen Arbeitsverzeichnisse; sie belegen keine Host-Abnahme und keine finale committete Revision. Die aktuellen Kandidaten sind Parent `2547a4f5` und Framework `de557e2a`; die zugehörigen Logs liegen unter `/var/tmp/codex/ModSecurity-conector/runs/apache-closeout-20261211/candidate-de557/logs/`. Spätere Änderungen benötigen dazu passende Nachweise.

## Security-Auswirkung

Die geänderte Grenze ist die Freigabe von Antwortbytes im Verhältnis zu einer disruptiven Phase-4-Entscheidung. Eine vor dem Commit erreichte Entscheidung muss die Freigabe der aktuellen terminalen Brigade verhindern können. Für progressive Antworten gilt weiterhin die bestehende gemessene Richtlinie nach dem Commit. Secrets-Prüfungen und die SonarQube-Cloud-Analyse in CI sind eigenständige Anforderungen; weder eine erfolgreiche statische Prüfung noch die Quellprüfung belegt die Vertraulichkeit von Antworten auf dem Host.

## Runtime-Evidence

Für den Kandidaten Parent `2547a4f5` / Framework `de557e2a` bestanden der native Apache-Build, die Konfigurationsladung, der Start und alle 54 Apache-Smoke-Fälle. Die 15 registrierten H2-Wire-Fälle bestanden mit ihren ursprünglichen Bundle-Validatoren. Der originale Runner `rogue-error-document-h2` bestand: HTTP/2 403 auf Stream 1 mit Regel `2190401`, gefolgt von HTTP/2 200 auf Stream 3 derselben Verbindung. Der H1-Gegenlauf bestand ebenfalls mit 403 und Regel `2190401`. Die aktuelle H1-Konfigurationsgruppe bestand mit 5/5, die fünf H1-Current-Response-Modi bestanden, und das ursprüngliche H1-SDK-Append-Fehlerorakel bestand mit einem tasklokalen Modul aus den Kandidatenquellen. Die aktuelle Apache-Autotools-Bootstrap-Prüfung bestand. Die Nachweise liegen unter `candidate-de557/` in der externen Laufwurzel des Auftrags. Vollständiger H1-Lifecycle, die H2-SDK-Fehlergruppe, vollständige Parent-/Framework-Suiten, unabhängiger Audit, exakte PR-Head-Gates und die Abnahme des integrierten Masters bleiben offen. Historische Ergebnisse werden nicht auf diesen Kandidaten übertragen.

## Bekannte Einschränkungen

Diese Hostnachweise des Kandidaten belegen die beobachtete HTTP/2-Antwortsperre und den Folgeaufruf auf derselben Verbindung für das geprüfte Paar. Sie belegen weder den vollständigen H1-Lifecycle mit 21 Fällen noch die H2-SDK-Append-Fehlergruppe oder die Abnahme eines späteren PR-Heads und des integrierten Masters. Dafür sind die ursprünglichen Validatoren und passende revisionsgebundene Nachweise erforderlich.

## Verbleibende Risiken

Die Apache-Änderung und ihre Framework-Fixture-Abhängigkeit müssen in Abhängigkeitsreihenfolge ausgeliefert werden. Eine spätere Änderung von Quelle, Framework-Pin oder Master-Revision verlangt passende Nachweise. Die bekannte ErrorDocument-Regression besteht auf dem aktuellen Kandidaten; Prüfungen auf dem finalen Head und dem integrierten Master bleiben Abschlussbedingungen.

## Nicht ausgeführte Prüfungen mit Begründung

Die Validierung läuft. Vollständiger H1-Lifecycle, H2-SDK-Fehlergruppe, vollständige vorgeschriebene Suiten, unabhängiger Schlussaudit, finale PR-CI- und SonarQube-Cloud-Prüfungen sowie die Abnahme des integrierten Masters besitzen in dieser Fassung des Change Records noch kein terminales erfolgreiches Ergebnis. Derselbe Record wird mit den erforderlichen Ergebnissen fortgeschrieben.

## Finaler Diff- und Review-Status

Dieser Record beschreibt den aktuellen Parent-Kandidaten und seine beobachteten Prüfungen. Finale Diff-Prüfung, abgeschlossene CI- und Cloud-Prüfungen, Integration und Wiederherstellung stehen im aktiven Ausführungsplan noch aus; eine erfolgreiche Master-Integration wird hier nicht behauptet.
