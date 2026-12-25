# ADR-006: Kriterien für produktionsreife Connectoren

**Sprache:** [English](ADR-006-production-readiness-criteria.md) | Deutsch

## Schnellorientierung

Dieses ADR legt fest, wann einer der vier Connectoren, Apache, NGINX, HAProxy
und lighttpd, als produktionsreif gelten darf. Ein Connector bekommt diese
Bezeichnung erst, wenn er für ein Release alle acht Kriterien R1 bis R8 unten
erfüllt. R1 ist der Funktionsumfang, den der Owner festgelegt hat. R2 bis R8
machen ihn nachweisbar und betreibbar. Das ADR erklärt keinen Connector für
produktionsreif.

## ID

ADR-006

## Status

proposed

## Date

2026-12-25

## Context

Am 25.12.2026 haben alle vier Connectoren die lokalen Live-Tests bestanden:
Phase 1 bis 4 in den Modi `safe`, `strict` und `off`, HTTP/1.1 und HTTP/2,
HTTP/3 dort, wo der Host es anbietet, und das OWASP CRS 4.30.0. Die
[README](../../README.de.md) sagt trotzdem, dass keiner für den
Produktivbetrieb freigegeben ist, aus drei Gründen:

- Die Live-Tests liefen mit lokalen Skripten, die in keinem Repository liegen.
  Niemand sonst kann sie wiederholen, und eine spätere Änderung kann das
  Verhalten unbemerkt brechen.
- Es wurde kein Nachweislauf aufgezeichnet. In den Capability-Dateien steht
  deshalb `implemented_not_asserted`.
- Es gibt keinen Lasttest und keine schriftliche Regel, wann ein Connector als
  reif gilt. [Tests und Nachweise](../testing-and-evidence.de.md) legt fest,
  wann ein einzelnes Ergebnis als belegt gilt, nicht wann ein ganzer Connector
  es ist.

Am 25.12.2026 hat der Owner entschieden, dass alle vier Connectoren
produktionsreif werden sollen, und festgelegt, was das heißt: Jeder Connector
läuft, ist gehärtet, spricht HTTP/1.1, HTTP/2 und HTTP/3, beherrscht Phase 1
bis 4 in jedem der Modi `off`, `safe` und `strict` und schreibt sein eigenes
Phase-4-Log. Der Betreiber wählt, ob dieses Log in eine eigene Datei oder in
das allgemeine Log des Hosts geht. Die Ziellast hat der Owner diesem ADR
überlassen.

Zwei Tatsachen der Hosts schränken das ein:

- Apache 2.4 und lighttpd 1.4 haben kein HTTP/3. Ihre Capability-Dateien sagen
  `not_implemented` für `http3_downstream` und `http3_quic`. Die
  HTTP/3-Arbeit für Apache ist upstream experimentell und kein Teil eines
  2.4-Release; lighttpd hat HTTP/3 nur auf seiner Roadmap.
- HAProxy und lighttpd laufen nur als gepatchte Hosts. Wer sie produktiv
  betreibt, muss den Patch auch aktuell halten, wenn der Host ein
  Sicherheitsrelease veröffentlicht.

Heute schalten Apache und NGINX das allgemeine Log mit
`modsecurity_use_error_log` und setzen das eigene Log mit
`modsecurity_phase4_log`. lighttpd setzt beides in seiner Runtime-Datei mit
`use_error_log` und `event_path`. HAProxy hat `events-file` für das eigene Log,
aber keinen Schalter für das allgemeine Log.

## Decision

Ein Connector ist für ein Release produktionsreif, wenn er in diesem Release
alle Kriterien R1 bis R8 erfüllt. Jeder Connector wird für sich bewertet. Die
vier Connectoren müssen die Bezeichnung nicht gleichzeitig erreichen.

| Nr. | Kriterium | Erfüllt, wenn |
| --- | --- | --- |
| R1 | Funktionsumfang | Erlauben, Ablehnen und Umleiten funktionieren in jeder der Phasen 1 bis 4 und in jedem der Modi `off`, `safe` und `strict`, über HTTP/1.1, HTTP/2 mit und ohne TLS und HTTP/3. Der Connector schreibt sein eigenes Phase-4-Log als JSONL, ohne Body-Inhalte und mit denselben Feldern in allen vier Connectoren. Eine Einstellung wählt die eigene Log-Datei, das allgemeine Log des Hosts, beides oder keines, mit derselben Bedeutung in allen vier Connectoren. |
| R2 | Aufgezeichneter Nachweis | `make no-crs-baseline-<connector>` und `make evidence-check-<connector>` enden für die Release-Revision mit Exit-Code 0 auf derselben Run-ID. Jede Capability, die das Release zusagt, steht auf `verified` und nennt diesen Lauf. |
| R3 | Regressionstests in der CI | Die Tests aus R1, das Zurückhalten des Request-Bodys, Kompression, CRS, Reload und abgebrochene Clients laufen als Framework-Fälle. Die CI führt sie für jeden Pull Request aus, der den Connector oder `common/` ändert, und ein Fehler blockiert den Merge. |
| R4 | Ziellast | Der Lastlauf unten besteht jede Schwelle. |
| R5 | Speichersicherheit und Härtung | Die R3-Tests und ein Lastlauf von 10 Minuten mit 100 Verbindungen bestehen in einem Build mit AddressSanitizer und UndefinedBehaviorSanitizer ohne Befund. Das Common-Fuzzing besteht. CodeQL und Sonar melden keinen offenen Befund der Schwere high oder critical im Connector oder in `common/`. Alle vier Connectoren werden mit denselben Härtungs-Flags gebaut: `-fstack-protector-strong`, `-fstack-clash-protection`, `-fcf-protection`, `-D_FORTIFY_SOURCE=3`, PIE und `-Wl,-z,relro,-z,now`. Der Host betreibt seine Worker ohne Root-Rechte. |
| R6 | Gepflegter Host-Build | Der Build nimmt Host, libModSecurity, CRS und den QUIC-Vorsatz aus R1 aus festgelegten Versionen mit geprüften Prüfsummen. Nach einem Sicherheitsrelease einer dieser Komponenten folgen innerhalb von 14 Tagen die Version, der Patch eines gepatchten Hosts und die R3-Tests. Die CI baut einen gepatchten Host aus seinen festgelegten Quellen und schlägt fehl, wenn der Patch nicht mehr passt. |
| R7 | Betriebsanleitung | Die Connector-Anleitung beschreibt Installation, eine minimale und eine CRS-Konfiguration, die empfohlenen Limits, den Betrieb ohne Root-Rechte, Dateirechte, die Wahl des Logs, Rotation und Datenschutz des Audit-Logs, TLS, HTTP/3, Reload, Upgrade und Rollback, was überwacht werden soll, das Verhalten bei einem Fehler der Engine und die bekannten Grenzen. Jede Beispielkonfiguration besteht `make check-config-<connector>`. |
| R8 | Release | Ein Git-Tag mit semantischer Version auf `master`. Die Release Notes nennen für jeden reifen Connector die Host-Version, die Versionen von libModSecurity und CRS, die Run-ID des Nachweislaufs, den Lastbericht und die bekannten Grenzen. |

### HTTP/3 für Apache und lighttpd

NGINX und HAProxy bedienen HTTP/3 selbst. Der Stand der beiden anderen Hosts am
25.12.2026:

- Apache: `mod_http3` liegt seit dem 30.10.2026 im httpd-Trunk. Seine README
  nennt es experimentell und nicht für den Produktivbetrieb. Kein 2.4-Release
  enthält es, und ein Termin für eine Rückportierung ist nicht bekannt.
- lighttpd: Weder 1.4.83 noch 1.4.85 erwähnen HTTP/3. Es steht ohne
  Zielversion auf der Roadmap.

Für Apache und lighttpd gilt HTTP/3 in R1 deshalb als erfüllt, wenn ein
dokumentierter QUIC-Vorsatz HTTP/3 annimmt und jede Anfrage über HTTP/2 an den
Host weitergibt und die R1-Tests Ende zu Ende durch diesen Vorsatz bestehen.
Der Vorsatz prüft selbst nichts; jede Entscheidung trifft der Connector im
Host. Der Vorsatz gibt die Client-Adresse mit dem PROXY-Protokoll weiter, damit
Regeln die Adresse des Clients sehen und nicht die des Vorsatzes. Eine eigene
Testspur betreibt den Apache-Connector mit dem `mod_http3` aus dem Trunk, damit
natives HTTP/3 den Vorsatz ersetzen kann, sobald ein 2.4-Release das Modul
enthält. Diese Spur zählt nicht für R1. Der Owner bestätigt diesen Weg noch.
Wählt er einen anderen, ändert sich dieser Abschnitt, bevor das ADR angenommen
wird.

### Ziellast

Der Lastlauf vergleicht drei Aufbauten auf derselben Maschine. Der Host läuft
als Reverse Proxy vor einem kleinen statischen Backend.

| Aufbau | Inhalt |
| --- | --- |
| A | Host ohne Connector |
| B | Connector mit einem kleinen Regelsatz aus zehn Regeln |
| C | Connector mit OWASP CRS 4.30.0 auf Paranoia-Level 1 |

Jeder Aufbau läuft mit 100, 1000 und 5000 gleichzeitigen Verbindungen, mit
Antworten von 1 KiB und von 64 KiB und mit POST-Anfragen mit einem Body von
16 KiB. Jede Stufe läuft 5 Minuten nach einer Aufwärmphase von 1 Minute.
Gemessen werden HTTP/1.1, HTTP/2 und HTTP/3. Ein Dauerlauf hält 1000
Verbindungen mit gemischtem Verkehr 60 Minuten lang auf Aufbau C. Jede zehnte
Anfrage enthält einen Angriff, den die Regeln ablehnen müssen. Die
Referenzmaschine hat 4 CPU-Kerne und 16 GB Speicher. Der Bericht nennt die
Maschine, das Betriebssystem und die Versionen von Host, libModSecurity, CRS
und Lastgenerator.

| Schwelle | Anforderung |
| --- | --- |
| Entscheidungen | Jede Angriffsanfrage wird abgelehnt, und keine andere Anfrage wird abgelehnt. |
| Stabilität | Kein Absturz, kein neu gestarteter Worker, keine Out-of-Memory-Meldung. Aufbau B und C haben keine `5xx`-Antwort, die Aufbau A nicht auch hat. |
| Host-Grenzen | Bei 5000 Verbindungen liegt der Anteil fehlgeschlagener oder abgelaufener Anfragen höchstens 0,1 Prozentpunkte über dem von Aufbau A. |
| Speicher | In Aufbau B braucht der Host je gleichzeitiger Verbindung höchstens 128 KiB mehr Speicher als in Aufbau A. Zwei Minuten nach dem Dauerlauf liegt der Speicher höchstens 10 % über dem Wert davor, und die offenen Deskriptoren sind wieder auf ihrem Wert davor. |
| Mehraufwand | Bei 1000 Verbindungen und Antworten von 1 KiB erreicht Aufbau B mindestens 50 % der Anfragen pro Sekunde von Aufbau A. Sein 99. Latenz-Perzentil liegt höchstens 20 ms über dem von Aufbau A. |
| Untergrenze mit CRS | Bei 1000 Verbindungen und Antworten von 1 KiB schafft Aufbau C auf der Referenzmaschine mindestens 1000 Anfragen pro Sekunde. |
| Regression | Im Vergleich zum letzten aufgezeichneten Lastbericht auf einer gleichartigen Maschine verliert Aufbau C höchstens 20 % seiner Anfragen pro Sekunde, und sein 99. Latenz-Perzentil wächst um höchstens 20 %. |

Diese Werte sind der Ausgangspunkt. Eine spätere Aktualisierung dieses ADR darf
sie verschärfen. Lockern braucht eine Entscheidung des Owners.

### Bezeichnung und Entzug

Die README-Tabelle und die Connector-Anleitung zeigen bei einem reifen Connector
„produktionsreif seit `<version>`“. Die Bezeichnung wird entzogen, wenn R3 auf
`master` fehlschlägt und nicht innerhalb von 7 Tagen behoben ist, wenn einem
Sicherheitsrelease aus R6 nicht innerhalb von 14 Tagen gefolgt wird oder wenn
ein Befund aus R5 länger als 14 Tage offen bleibt.

## Alternatives

- **Bezeichnung nach den lokalen Live-Tests.** Nicht gewählt: Niemand sonst
  kann diese Tests wiederholen, und nichts verhindert eine Regression.
- **Nur Apache und NGINX auszeichnen und die gepatchten Hosts experimentell
  lassen.** Nicht gewählt: Der Owner will alle vier Connectoren produktiv
  einsetzen. Stattdessen macht R6 die Pflege der Patches zum Kriterium.
- **HTTP/3 nur dort, wo der Host es anbietet.** Nicht gewählt: Der Owner will
  HTTP/3 für alle vier Connectoren.
- **HTTP/3 in Apache und lighttpd hineinpatchen.** Nicht gewählt: Keiner der
  beiden Hosts hat veröffentlichten HTTP/3-Code, auf dem man aufbauen könnte.
  Ein eigener QUIC-Stack wäre eine große neue Angriffsfläche und eine dauerhafte
  Wartungslast.
- **Nur absolute Durchsatzziele.** Nicht gewählt: Absolute Zahlen hängen von der
  Maschine ab. Die Schwellen vergleichen mit Aufbau A auf derselben Maschine und
  behalten nur eine niedrige absolute Untergrenze.
- **Ein externes Sicherheitsaudit als Kriterium.** Vorerst nicht gewählt: Dafür
  gibt es weder einen Auftragnehmer noch ein Budget. Eine spätere
  Aktualisierung dieses ADR kann es aufnehmen.

## Consequences

- Die CI-Zeit wächst: R3 führt die Live-Tests für jeden Connector aus, und R5
  fügt Sanitizer-Builds hinzu. Lastläufe finden vor einem Release statt, nicht
  für jeden Pull Request.
- HAProxy und lighttpd brauchen laufende Arbeit an ihren Patches. Ohne diese
  Arbeit verlieren sie die Bezeichnung nach 14 Tagen.
- Apache und lighttpd brauchen für HTTP/3 einen QUIC-Vorsatz, den Betreiber als
  weitere Komponente betreiben und aktualisieren. Hinter dem Vorsatz sehen
  Regeln HTTP/2 als Protokoll einer Anfrage, die der Client über HTTP/3
  geschickt hat.
- HAProxy braucht einen Schalter für das allgemeine Log, wie die anderen drei
  Connectoren.
- Die Bezeichnung ist nicht mehr dauerhaft. Sie hängt vom aktuellen Release und
  vom Zustand von `master` ab.
- Zuständigkeit: Der Parent verantwortet die Kriterien, die
  Betriebsanleitungen und die Releases. Das Framework verantwortet die
  wiederverwendbaren Live-Test-Runner und das Last-Harness.

## Security impact

Die Bezeichnung erhöht das Vertrauen, das Betreiber in einen Connector setzen.
Die Kriterien decken deshalb Speichersicherheit und Härtung (R5), die
Geschwindigkeit von Sicherheitsupdates für Host, Engine und QUIC-Vorsatz (R6)
und das dokumentierte Verhalten bei einem Fehler der Engine (R7) ab.

Das Phase-4-Log enthält nur Metadaten und keine Body-Inhalte. Geht es in das
allgemeine Log des Hosts, gelten die Rechte und die Aufbewahrung dieses Logs.

Restrisiken bleiben außerhalb des Connectors: Fehler in libModSecurity oder im
CRS, Fehlalarme der Regeln und Backend-Antworten, die schon komprimiert sind und
deshalb nicht geprüft werden. Für Apache und lighttpd ist der QUIC-Vorsatz eine
weitere Komponente, die Anfragen vor dem Host verarbeitet. Das Laden von Regeln
über eine URL bleibt abgeschaltet. Eine zurückgehaltene Antwort braucht bis zu
64 KiB Speicher je Verbindung. Die Speicher-Schwelle aus R4 und die Host-Limits
begrenzen das.

## Test and evidence impact

- Neue Framework-Fälle für R1 und die weiteren Live-Tests (R3), einschließlich
  der Wahl des Logs und HTTP/3 durch den QUIC-Vorsatz.
- Ein Last-Harness mit festem Berichtsformat (R4).
- Ein Sanitizer-Build der Connectoren und von `common/`, sein CI-Job und eine
  Prüfung der Härtungs-Flags (R5).
- Ein Nachweislauf je Connector und Release (R2).
- Dieses ADR ändert kein Testergebnis und macht keine Laufzeitaussage. Bis R1
  bis R8 erfüllt sind, bleibt jeder Connector bei `implemented_not_asserted`.

## Affected documentation

- [README.de.md](../../README.de.md): Statusabschnitt
- [Betrieb und Sicherheit](../operations-and-security.de.md): R7 und die
  Lastberichte
- [Tests und Nachweise](../testing-and-evidence.de.md): Last- und
  Sanitizer-Läufe
- `connectors/*/TODO.de.md` und die Connector-Anleitungen unter
  [docs/connectors](../connectors/README.de.md)
