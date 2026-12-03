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
- Der erste mechanische Schnitt erhält den präprozessierten Quelltext
  (`gcc -E -P`) und das kompilierte Objekt. Ein anschließender Diagnosefix
  verwendet nur festen Text beim Ablehnen entfernter Body-Limit-Optionen;
  die Ablehnung bleibt unverändert.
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
- Die Diagnose für entfernte Optionen nennt die drei alten Namen in einem
  festen Literal. Sie interpoliert den Konfigurationsschlüssel nicht mehr
  in stderr. Die exakten Vergleiche und die Ablehnung bleiben unverändert.
- Ein einmaliges Werkzeug hat die Datei an dreizehn eindeutigen Ankerzeilen
  geschnitten und den Round-Trip geprüft, bevor es schrieb. Das Werkzeug ist
  nicht Teil des Repositorys.
- Das Framework liest die Runtime über die Includes (Framework-PR #226,
  Change-Record `CR-20261203-b11-spop-runtime-reader`). Bis der Bot-Pin diese
  Framework-Revision bringt, lesen Framework-Quellverträge nur die
  Hauptdatei.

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

Folgende Prüfungen liefen nach dem festen Diagnosefix mit explizitem
Framework `5e2dfc17` und der isolierten Parent-Quelle:

| Befehl | Ergebnis |
| --- | --- |
| Laufprivater kompilierter `config_set()`-Verhaltensprüfer | PASS: sieben Kontrollen; Ablehnung entfernter Optionen, unbekannte/eingeschleuste Schlüssel und gültiger Delegate |
| `python -m unittest` für `test_haproxy_spop_config_security_contract`, `test_haproxy_spop_resource_limits_contract`, `test_haproxy_spop_runtime_source` mit `ON_DEMAND_TESTS=1` | 14 Tests, 13 PASS, 1 übersprungen, weil kein Runtime-Binary ausgewählt war |
| `rtk bypass make check-haproxy-common-adoption check-connector-config-reference PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0` mit expliziten Python-/Framework-Pfaden | PASS; 21 generierte Dateien aktuell |
| `rtk bypass make check-bilingual-docs check-doc-links` mit expliziten Python-/Framework-Pfaden; `new-change-record.py check`; `git diff --check` | PASS; Change-Record-Prüfung deckt nur Struktur ab |

## Security-Auswirkung

Der erste Schnitt erhält den Compiler-Tokenstrom. Der spätere Fix für
`csecurity:S5145` gibt beim Ablehnen von `request-body-limit`,
`response-body-limit` oder `body-limit-action` ein vertrauenswürdiges Literal
aus. Die bestehenden exakten Vergleiche begrenzten diesen Zweig bereits auf
diese drei Namen; beliebiger eingeschleuster Text konnte ihn nicht erreichen.
Das Entfernen des Schlüsselarguments beseitigt auch den mehrdeutigen Fluss
vom Konfigurationseingang zum Log. Alle drei Optionen bleiben abgelehnt.

## Runtime-Evidence

Kein neuer Host-Traffic. Die Objektidentität gilt für den ersten mechanischen
Schnitt. Für den Diagnosefix wurde das extrahierte echte `config_set()` mit
`-std=c17 -Wall -Wextra -Werror` kompiliert: Es lehnte alle drei entfernten
Optionen mit der festen Diagnose und drei unbekannte/mit CR/LF versehene
Schlüssel ohne Ausgabe ab und akzeptierte einen gültigen Endpunkt über seinen
Delegate. Die Delegates waren Stubs; diese fokussierte Prüfung qualifiziert
keine vollständige native Runtime.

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

- Live-HAProxy-Läufe: Dieser Nachtrag ändert nur die Diagnose einer
  abgelehnten Option; kein Host-Lauf wurde wiederholt. Die Objektidentität
  wurde vor diesem Fix belegt.
- Framework-Quellverträge mit dem aktuell gepinnten Framework: Sie lesen nur
  die Hauptdatei und schlagen voraussichtlich fehl, bis der Bot-Pin die
  Framework-Änderung bringt. Bis dahin bleibt dieser Pull Request rot.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
CI, Review und das Quality Gate von SonarQube Cloud werden am Pull Request
abgelesen; dieser Record trifft dazu keine Aussage.
