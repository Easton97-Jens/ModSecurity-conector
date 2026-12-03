# Change Record: CR-20261203-b11-spop-runtime-split

**Sprache:** [English](CR-20261203-b11-spop-runtime-split.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-b11-spop-runtime-split |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `d53dff08949dcf5e73bbd01fad951eea8438b589` |

## Motivation und Problemstellung

Review-Punkt B11: `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
hatte 6154 Zeilen. Wire-Codec, NOTIFY-Parsing, Konfiguration, Decision-Log,
Transaktions-Cache, Owner-Queue, native Brücke, Verbindungsbehandlung und
Agent-Start lagen in einer Datei. Das erschwerte Review und Navigation.

## Akzeptanzkriterien

- Die Runtime ist nach Verantwortung in dreizehn private Teile
  `connectors/haproxy/src/haproxy_spop_runtime_<bereich>.h` geteilt. Jeder
  Teil ist ein zusammenhängender Ausschnitt der Originaldatei in
  ursprünglicher Reihenfolge, ergänzt um einen Kopfkommentar.
- `haproxy_spop_diagnostic_runtime.c` behält die Includes, bindet die Teile in
  fester Reihenfolge ein und behält die Kommandozeile. Der Agent bleibt eine
  Übersetzungseinheit; keine Funktion ändert ihre Bindung.
- Der präprozessierte Quelltext (`gcc -E -P`) und das kompilierte Objekt sind
  vor und nach dem Schnitt identisch.
- Die SPOA-Runtime wird neu gebaut, wenn sich ein Teil ändert.
- `SOURCE_MAP.json`, `ORIGIN.md`/`.de.md` und `src/README.md`/`.de.md` nennen
  die Teile. Die generierte Konfigurationsinventur nennt den Teil mit dem
  Konfigurationsparser.

## Implementierungsentscheidung und Begründung

- Eine Übersetzungseinheit mit eingebundenen Teilen lässt alle Funktionen
  `static`. Getrennte Übersetzungseinheiten bräuchten exportierte
  Deklarationen für die Funktionen, die White-Box-Tests und
  Framework-Verträge aufrufen.
- Die Teile verwenden `.h`: Die C/C++-Analyse von SonarQube Cloud indexiert
  nur `.c` und `.h`. `.inc`-Teile nähmen rund 5000 Zeilen aus der Analyse, und
  `.c`-Teile würden von Werkzeugen, die alle `.c`-Dateien scannen, einzeln
  kompiliert.
- Die Teile haben keine Include-Guards: Jeder ist ein Ausschnitt, der nur an
  seiner Include-Position gültig ist; ein Kopfkommentar sagt das.
- Ein einmaliges Werkzeug hat die Datei an dreizehn eindeutigen Ankerzeilen
  geschnitten und den Round-Trip geprüft, bevor es schrieb. Das Werkzeug ist
  nicht Teil des Repositorys.
- Das Framework liest die Runtime über die Includes (Framework-PR #226,
  Change-Record `CR-20261203-b11-spop-runtime-reader`). Bis der Bot-Pin diese
  Framework-Revision bringt, lesen Framework-Quellverträge nur die
  Hauptdatei.
- Nacharbeit: SonarQube Cloud wertet den verschobenen Code als neu. Auf
  `master` war der Log-Injection-Fund `csecurity:S5145` in `config_set()` an
  der alten Datei als False Positive markiert; die Markierung wandert nicht
  mit. Die Meldung zu entfernten Schlüsseln gibt jetzt eine Konstante aus,
  die die drei Schlüssel nennt, statt den übergebenen `key` auszugeben. Das
  ist der einzige beabsichtigte Unterschied zum Schnitt.

## Geänderte Dateien

- `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
- `connectors/haproxy/src/haproxy_spop_runtime_*.h` (13 neue Dateien)
- `connectors/haproxy/Makefile`
- `connectors/haproxy/SOURCE_MAP.json`
- `connectors/haproxy/ORIGIN.md`
- `connectors/haproxy/ORIGIN.de.md`
- `connectors/haproxy/src/README.md`
- `connectors/haproxy/src/README.de.md`
- `reports/connector-configuration-inventory.json` (generiert)
- `reports/audits/change-records/CR-20261203-b11-spop-runtime-split.md`
- `reports/audits/change-records/CR-20261203-b11-spop-runtime-split.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Einmaliges Schnittwerkzeug mit Round-Trip-Prüfung; seine 5 Selbsttests (Include-Reihenfolge, Abweichung bricht vor dem Schreiben ab, Rollback bei Schreibfehler, fremde Temporärdatei bleibt, vorhandener Teil wird nicht überschrieben) | PASS |
| `gcc -E -P` der Runtime mit den Flags von `build-spoa-runtime`, auf der Basis-Revision und auf diesem Branch | identische präprozessierte Ausgabe (9170 Zeilen) |
| `make -C connectors/haproxy build-spoa-runtime` mit dem gepinnten libModSecurity, auf der Basis-Revision und auf diesem Branch | PASS ohne Warnungen; Runtime-Objekte nach `objcopy --strip-debug -R .comment` identisch (Debug-Daten enthalten den Checkout-Pfad) |
| `make check-connector-parser-fuzz` mit `ON_DEMAND_TESTS=1` und dem Framework-Branch | PASS; das SPOP-Payload-Ziel lief 692252 Eingaben in 30 s und meldet die Funktionen in ihren Teildateien |
| `ci/tools/generate-connector-config-reference.py`, sein `--check` und `check-connector-config-reference.py` mit dem Framework-Branch | 30 `source_file`-Einträge nennen jetzt `haproxy_spop_runtime_config.h`; beide Prüfungen PASS |
| Aktiver Test-Runner `--check` mit dem Framework-Branch | PASS |
| `make check-repository-architecture`, `check-bilingual-docs`, `check-doc-links`, `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check` | PASS |
| Framework-HAProxy-Vertragsauswahl (`ON_DEMAND_TESTS=1`, 535 Tests) mit Framework-PR #226, auf der Basis-Revision und auf diesem Branch | auf beiden dieselben 48 fehlschlagenden Tests |
| Dieselbe Auswahl auf diesem Branch mit einer lokalen, nicht gepushten Nachbildung des Bot-Pins auf #226 | 37 fehlschlagende Tests, jeder scheitert auch mit Framework-`master` am ungeteilten Parent; die übrigen 11 sind Workflow-Verträge, die den Pin brauchen |

## Security-Auswirkung

Keine auf das Produktverhalten: Bis auf die Meldung zu entfernten Schlüsseln
sieht der Compiler denselben Tokenstrom. Die drei entfernten Schlüssel werden
weiterhin mit `-1` abgelehnt; die Meldung nennt sie als Konstanten und gibt
den übergebenen Schlüssel nicht mehr aus.

## Runtime-Evidence

Kein neuer Host-Traffic. Das identische Objekt des Schnitts und die
Framework-Quellverträge zeigen, dass das Runtime-Verhalten bis auf den
Meldungstext zu entfernten Schlüsseln unverändert ist. Nach dieser Nacharbeit
bestand `build-spoa-runtime` ohne Warnungen, `check-haproxy-common-adoption.py`
und die Konfigurationsreferenz `--check` bestanden, und die HAProxy-Konfigurations-
und Sonar-Reliability-Testmodule zeigten dieselben fünf Fehler wie `master`.

## Bekannte Einschränkungen

- Die Teile hängen von ihrer Reihenfolge ab: Jeder Teil braucht die
  Definitionen der Teile davor. Der Kopfkommentar und `src/README.de.md`
  sagen das.
- `capabilities.json` und die Beispielkonfigurationen nennen weiter die
  Hauptdatei als Runtime-Quelle; sie bleibt der Einstiegspunkt.

## Verbleibende Risiken

Eine spätere Änderung kann Code in den falschen Teil verschieben. Die Teile
bleiben eine Übersetzungseinheit; das betrifft die Lesbarkeit, nicht das
Verhalten.

## Nicht ausgeführte Prüfungen mit Begründung

- Live-HAProxy-Läufe: Das kompilierte Objekt ist unverändert, darum wurde
  kein Host-Lauf wiederholt.
- Framework-Quellverträge mit dem aktuell gepinnten Framework: Sie lesen nur
  die Hauptdatei und schlagen voraussichtlich fehl, bis der Bot-Pin die
  Framework-Änderung bringt. Bis dahin bleibt dieser Pull Request rot.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
CI, Review und das Quality Gate von SonarQube Cloud werden am Pull Request
abgelesen; dieser Record trifft dazu keine Aussage.
