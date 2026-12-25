# Change Record: CR-20261225-production-readiness-criteria

**Sprache:** [English](CR-20261225-production-readiness-criteria.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-production-readiness-criteria |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `e35695dd826a294123a4d02a0d98241082f6f26a` |

## Motivation und Problemstellung

Alle vier Connectoren haben die lokalen Live-Tests bestanden, aber das Repository hat keine Regel dafür, wann ein Connector als produktionsreif gilt. Der Owner hat am 25.12.2026 entschieden, dass alle vier Connectoren, Apache, NGINX, HAProxy und lighttpd, produktionsreif werden sollen: Sie laufen, sind gehärtet, sprechen HTTP/1.1, HTTP/2 und HTTP/3, beherrschen Phase 1 bis 4 in jedem der Modi `off`, `safe` und `strict` und schreiben ihr eigenes Phase-4-Log, dessen Ziel der Betreiber wählt. Die Ziellast hat der Owner dieser Änderung überlassen.

## Akzeptanzkriterien

- Ein ADR nennt jedes Kriterium, das ein Connector erfüllen muss, bevor er als produktionsreif bezeichnet werden darf, jeweils mit einer messbaren Bedingung.
- Der Funktionsumfang des Owners ist das erste Kriterium, einschließlich der Wahl zwischen eigenem Log und allgemeinem Log des Hosts.
- Das ADR sagt, wie Apache und lighttpd, deren Hosts kein veröffentlichtes HTTP/3 haben, zu HTTP/3 kommen.
- Das ADR legt eine Ziellast mit Schwellen fest, die ein Lastlauf bestehen oder verfehlen kann.
- Das ADR deckt die Pflege der gepatchten Hosts HAProxy und lighttpd ab.
- Das ADR erklärt keinen Connector für reif und ändert keinen Capability-Status.
- Die README verlinkt die Kriterien in beiden Sprachen.

## Implementierungsentscheidung und Begründung

- Neues ADR-006 mit acht Kriterien R1 bis R8: Funktionsumfang, aufgezeichneter Nachweis, Regressionstests in der CI, Ziellast, Speichersicherheit und Härtung, gepflegter Host-Build, Betriebsanleitung und Release.
- HTTP/3 für Apache und lighttpd läuft über einen dokumentierten QUIC-Vorsatz, der über HTTP/2 weitergibt. Am 25.12.2026 lag `mod_http3` nur im httpd-Trunk und war als experimentell markiert, und lighttpd hatte kein HTTP/3. Eine eigene Testspur bereitet natives HTTP/3 für Apache vor. Der Owner bestätigt diesen Weg noch.
- R5 nennt die Härtungs-Flags, die alle vier Builds verwenden müssen, weil heute nur die Apache-Anleitung sie erwähnt.
- Die Last-Schwellen vergleichen einen Host mit und ohne Connector auf derselben Maschine, weil absolute Zahlen von der Maschine abhängen. Nur eine niedrige absolute Untergrenze mit CRS bleibt.
- Die Bezeichnung kann entzogen werden, damit ein reifer Connector nicht unbemerkt hinter Sicherheitsreleases zurückfällt.
- Die ADR-Nummer 006 wird verwendet, weil der ADR-Index die Nummern 001, 002, 004 und 005 für andere Entscheidungen vorschlägt.

## Geänderte Dateien

- `docs/decisions/ADR-006-production-readiness-criteria.md` und das deutsche Gegenstück
- `README.md` und `README.de.md`: Link auf die Kriterien im Statusabschnitt
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `make check-bilingual-docs` | Bestanden |
| `make check-doc-links` | Bestanden |
| `make check-variable-documentation` | Bestanden |
| `make report-governance` | Bestanden |
| `ci/tools/new-change-record.py check` | Bestanden |
| `git diff --check` | Bestanden |

## Security-Auswirkung

Die Änderung fügt nur Dokumentation hinzu. Sie ändert keinen Code, keine Konfiguration und keinen Test. Die Kriterien legen die Latte für die Bezeichnung produktionsreif höher: Speichersicherheit, einheitliche Härtungs-Flags, eine Frist von 14 Tagen für Sicherheitsreleases von Host, Engine und QUIC-Vorsatz und ein dokumentiertes Verhalten bei einem Fehler der Engine.

## Runtime-Evidence

Nicht anwendbar. Die Änderung macht keine Laufzeitaussage. Jeder Connector bleibt bei `implemented_not_asserted`.

## Bekannte Einschränkungen

- Die Last-Schwellen sind Startwerte, die ohne Messung festgelegt wurden. Der erste Lastlauf kann zeigen, dass eine Schwelle eine Entscheidung des Owners braucht.
- Die Kriterien R3, R4 und R5 brauchen Werkzeuge, die es noch nicht gibt: Framework-Fälle für die Live-Tests, ein Last-Harness und einen Sanitizer-Build.
- HAProxy hat noch keinen Schalter für das allgemeine Log, den R1 verlangt.
- Der HTTP/3-Weg für Apache und lighttpd wartet auf die Bestätigung des Owners.

## Verbleibende Risiken

- Die Referenzmaschine mit 4 CPU-Kernen entspricht vielleicht nicht den Maschinen eines Betreibers. Die relativen Schwellen begrenzen dieses Risiko.
- Der QUIC-Vorsatz für Apache und lighttpd ist eine weitere Komponente, die Anfragen vor dem Host verarbeitet.

## Nicht ausgeführte Prüfungen mit Begründung

- Kein Build und kein Host-Test, weil sich kein Code geändert hat.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gelesen. Links, die EN/DE-Paare und Leerzeichen wurden geprüft.
