# Change Record: CR-20261211-apache-precommit-terminal-intervention

**Sprache:** [English](CR-20261211-apache-precommit-terminal-intervention.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-apache-precommit-terminal-intervention |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `b18ce3d185855ceac8e3848bed4550822034f95e` |

## Motivation und Problemstellung

Ein Aufruf des Apache-Ausgabefilters kann die letzten Antwortdaten und EOS enthalten, bevor eine Antwort festgeschrieben wurde. Werden diese Daten vor der abschließenden Entscheidung in Phase 4 freigegeben, wird aus einer möglichen Intervention vor dem Commit eine späte Entscheidung. Auch ein tatsächlich leerer Produzentenaufruf zum Herstellen von Phase 3 darf vor der terminalen Entscheidung keine Antwortgrenze in nachgelagerten Filtern erzeugen. Diese Fälle betreffen die noch offene H2-ErrorDocument-Regression.

## Akzeptanzkriterien

Phase 4 vor der Freigabe einer terminalen Brigade auswerten, wenn die Antwort noch nicht festgeschrieben ist. Einen tatsächlich leeren Phase-3-Aufruf ohne Weitergabe an nachgelagerte Filter konsumieren. Progressive Ausgabe, First-Byte-Verhalten und bestehende Safe-/Strict-Aktionen für bereits festgeschriebene Antworten erhalten. Die vorgeschriebenen Apache-Suiten, H1, H2, alle vier Zusatzgruppen, den unabhängigen Schlussaudit und die H2-ErrorDocument-Regression mit ihren ursprünglichen Kriterien vollständig bestehen. Die Auslieferung verlangt abgeschlossene Analysen für die tatsächlichen PR-Heads mit null neuen SonarQube-Cloud-Issues und bestandenem Quality Gate sowie die anschließende Prüfung der integrierten Master-Revisionen und die Bereinigung.

## Implementierungsentscheidung und Begründung

Nach Vorbereitung und Normalisierung der aktuellen Brigade gibt `output_filter` für eine tatsächlich leere Brigade `APR_SUCCESS` zurück. Eine nichtterminale Brigade wird sofort freigegeben. Ist EOS vorhanden und `apache_phase4_response_committed` falsch, ruft der Filter `apache_output_filter_finish_response` für die gesamte aktuelle Brigade auf, bevor Daten weitergegeben werden. Der bereits festgeschriebene terminale Pfad behält seine bestehende Folge aus Aufteilung, Freigabe und Finalisierung. Die Entscheidung verwendet die im aktuellen Aufruf bereits vorhandene Brigade; Antwortdaten werden nicht über mehrere Ausgabefilteraufrufe hinweg zurückgehalten.

Das englische/deutsche Apache-README-Paar beschreibt dieses Verhalten terminaler Brigaden. Das Konfigurationsreferenzpaar und das Konfigurationsinventar wurden über ihren Quellgenerator neu erzeugt. Die abhängige Framework-Änderung liefert den benannten Produzentenpfad vor dem Commit und erhält die Kontrollen für progressive Produzenten sowie die bestehenden ErrorDocument-Prüfungen.

## Geänderte Dateien

`connectors/apache/src/msc_filters.c`, `examples/apache/README.md`, `examples/apache/README.de.md`, `examples/apache/configuration-reference.md`, `examples/apache/configuration-reference.de.md`, `reports/connector-configuration-inventory.json` und dieses englische/deutsche Change-Record-Paar. Die Framework-Auslieferung und der gesonderte Parent-PR zur Submodulaktualisierung behalten ihre eigenen Repository- und Auslieferungsgrenzen.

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

Bedarfsgesteuerte Prüfungen verwendeten `ON_DEMAND_TESTS=1`. Diese Ergebnisse qualifizieren die geprüften Schichten der aktuellen Arbeitsverzeichnisse; sie belegen keine Host-Abnahme und keine finale committete Revision. Laufbezogene Logs bleiben unter `<verified-run-root>/logs/` mit der Lauf-ID `apache-closeout-20261211`.

## Sicherheitsauswirkung

Die geänderte Grenze ist die Freigabe von Antwortbytes im Verhältnis zu einer disruptiven Phase-4-Entscheidung. Eine vor dem Commit erreichte Entscheidung muss die Freigabe der aktuellen terminalen Brigade verhindern können. Für progressive Antworten gilt weiterhin die bestehende gemessene Richtlinie nach dem Commit. Secrets-Prüfungen und die SonarQube-Cloud-Analyse in CI sind eigenständige Anforderungen; weder eine erfolgreiche statische Prüfung noch die Quellprüfung belegt die Vertraulichkeit von Antworten auf dem Host.

## Laufzeitnachweise

`make build-apache` bestand gegen das Arbeitsverzeichnis des Auftrags unter Verwendung des geprüften Apache-Komponenten-Caches. Der Befehl schloss die Buildstufe vor Konfigurationsprüfungen, Start oder Anfragen ab. `make check-config-apache` und die vollständigen Suiten laufen. Für den aktuellen Kandidaten liegt noch kein terminales H1-/H2- oder H2-ErrorDocument-Abnahmeergebnis vor. Historische Abnahmen früherer Parent-/Framework-Revisionen werden nicht auf diesen Kandidaten übertragen. Die vier Zusatzgruppen, der unabhängige Audit, die finale Prüfung des integrierten Masters und die Bereinigungsnachweise bleiben Bestandteil des aktiven Ausführungsplans.

## Bekannte Einschränkungen

Die abgeschlossenen Prüfungen decken Inventar, Dokumentation, Kompilierungsverträge und gezielte native Fixtures ab. Sie belegen kein vollständiges HTTPD-Lifecycle-Verhalten, TLS-ALPN, die Isolation eines H2-Stream-Resets, Verbindungswiederverwendung oder ErrorDocument-Verhalten. Diese Aussagen erfordern die vorgeschriebenen Hostläufe und ursprünglichen Validatoren für das finale Revisionspaar.

## Verbleibende Risiken

Die Apache-Änderung und ihre Framework-Fixture-Abhängigkeit müssen gemeinsam validiert und in Abhängigkeitsreihenfolge ausgeliefert werden. Eine spätere Änderung von Quelle, Framework-Pin oder Master-Revision verlangt passende Nachweise. Die H2-ErrorDocument-Regression bleibt im Abschlussumfang, bis ihre ursprünglichen Prüfungen bestehen.

## Noch ausstehende Prüfungen und Begründung

Die Validierung läuft. Für die vollständigen vorgeschriebenen Suiten, H1/H2, Zusatzgruppen, den unabhängigen Schlussaudit, finale PR-CI- und SonarQube-Cloud-Ergebnisse sowie die Abnahme des integrierten Masters ist in dieser Fassung des Change Records noch kein terminales erfolgreiches Ergebnis erfasst. Der Koordinator aktualisiert denselben Record, sobald die erforderlichen Nachweise vorliegen.

## Finaler Diff- und Review-Status

Dieser Record beschreibt den aktuellen Parent-Kandidaten und seine beobachteten Prüfungen. Finale Diff-Prüfung, abgeschlossene CI- und Cloud-Prüfungen, Integration und Wiederherstellung stehen im aktiven Ausführungsplan noch aus; eine erfolgreiche Master-Integration wird hier nicht behauptet.
