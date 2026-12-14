# Change Record: CR-20261205-b9-spop-runtime-modules

**Sprache:** [English](CR-20261205-b9-spop-runtime-modules.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261205-b9-spop-runtime-modules |
| Datum (UTC) | 2026-12-05 |
| Basis-Revision | `a09efd0338b3bc7ce5f4fb1768979baba83ac1b8` |

## Motivation und Problemstellung

Review-Punkt B9: B11 hat `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
auf dreizehn private Teile (`haproxy_spop_runtime_<bereich>.h`) verteilt, aber
die Hauptdatei band sie weiter ein. Die Runtime blieb damit eine
Übersetzungseinheit mit etwa 6150 Zeilen. Compiler, Sanitizer und statische
Analyse sahen weiter eine Einheit, und jede Funktion blieb darin `static`. Das
Review verlangte echte, einzeln kompilierte Module.

## Akzeptanzkriterien

- Die zwölf Teile nach `haproxy_spop_runtime_types.h` werden zu Modulen
  `haproxy_spop_runtime_<bereich>.c`, die einzeln kompilieren. Die Hauptdatei
  behält nur die Kommandozeile und `main` (229 Zeilen).
- Ein privater Header `haproxy_spop_runtime_internal.h` deklariert genau das,
  was mehr als eine Datei nutzt: Makros, Typen, Funktionsprototypen und
  gemeinsame Zustände. Alles andere bleibt im Modul `static`.
  `haproxy_spop_runtime_types.h` erhält einen Include-Guard.
- Das Makefile kompiliert jede Datei einzeln und linkt die Objekte. Die
  Variable `SPOP_RUNTIME_SOURCES` nennt zuerst die Hauptdatei und dann jedes
  Modul einmal; das Framework liest sie.
- Funktionsrümpfe ändern sich nicht. Der expandierte Text des Modullayouts
  im Framework kompiliert als eine Übersetzungseinheit.
- Der SPOP-Payload-Unit-Test linkt die Module und ruft die Decoder über die
  private Schnittstelle auf.
- `SOURCE_MAP.json`, `ORIGIN.md`/`.de.md`, `src/README.md`/`.de.md`, die
  Beispielkonfigurationen und das erzeugte Konfigurationsinventar nennen die
  Module.

## Implementierungsentscheidung und Begründung

- Ein gemeinsamer privater Header statt eines Headers pro Modul: Die Module
  rufen sich in viele Richtungen auf (Connections → Production → Owner-Queue
  → Native-Bridge → Decision-Log), und ein Header hält die gemeinsame
  Schnittstelle an einer prüfbaren Stelle.
- Nur Namen, die eine andere Datei nutzt, verlieren `static`. Der Rest eines
  Moduls behält interne Bindung; ein Modul verbirgt weiter seine Helfer.
- Die Build-Reihenfolge steht in einer Makefile-Zeile. Das Framework prüft,
  dass sie genau die Module auf der Platte nennt; ein vergessenes Modul
  scheitert damit geschlossen.
- Der Decoder-Unit-Test linkt jetzt die Module, statt die Hauptdatei
  einzubinden. So testet er die Decoder, wie der Agent sie linkt.
- Das Framework hat das Modullayout zuerst gelernt (Framework-Pull-Request
  #241, Change Record `CR-20261205-b9-spop-runtime-modules`), und die
  Änderung kam über das Submodul-Update (#529, Framework `74c6c3f4`) in
  dieses Repository. Dieser Pull-Request ändert keinen Gitlink.

## Geänderte Dateien

- `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
- `connectors/haproxy/src/haproxy_spop_runtime_internal.h` (neu)
- `connectors/haproxy/src/haproxy_spop_runtime_types.h` (Include-Guard)
- `connectors/haproxy/src/haproxy_spop_runtime_*.c` (12 neue Module; die 12
  bisherigen `.h`-Teile entfallen)
- `connectors/haproxy/Makefile`
- `connectors/haproxy/tests/haproxy_spop_payload_test.c`
- `common/tests/run-unit-tests.sh`
- `connectors/haproxy/SOURCE_MAP.json`
- `connectors/haproxy/ORIGIN.md`, `connectors/haproxy/ORIGIN.de.md`
- `connectors/haproxy/src/README.md`, `connectors/haproxy/src/README.de.md`
- `examples/haproxy/spoe-spop/{all,off,safe,strict}/spoa-agent.conf` (Kommentar)
- `reports/connector-configuration-inventory.json` (erzeugt)
- `reports/audits/change-records/CR-20261205-b9-spop-runtime-modules.md`
- `reports/audits/change-records/CR-20261205-b9-spop-runtime-modules.de.md`

## Ausgeführte Befehle

Alle Läufe nutzten die gepinnte libModSecurity auf der Basis `a09efd03` und
Framework `74c6c3f4` (der Pin seit #529). Die Rohlogs liegen im lokalen Laufverzeichnis des Betreibers
(`b9spop`).

| Befehl | Ergebnis |
| --- | --- |
| `make -C connectors/haproxy build-spoa-runtime` | PASS, ohne Warnungen |
| Jede Runtime-Datei einzeln mit gcc und clang, `-std=c17`, `-std=c23`, `-std=c2y`, `-Wall -Wextra -Werror` | 77 von 78 kompilieren; clang `-std=c2y` lehnt das glibc-Oktalmakro `O_WRONLY` in `haproxy_spop_runtime_support.c` ab. Die eine Übersetzungseinheit auf `master` scheitert genauso. |
| `MODE=all common/tests/run-unit-tests.sh` | PASS, plain und ASan; SPOP-Payload-Decoder 77 Fälle, 0 fehlgeschlagen |
| Framework `connector_native_tests/run.py --target haproxy-spop-runtime` | nativer Selbsttest `passed` |
| Framework `check-connector-parser-fuzz.sh`, `FUZZ_SECONDS=5` | PASS, drei Ziele |
| `ci/tools/generate-connector-config-reference.py`, dessen `--check` und `check-connector-config-reference.py` | 30 `source_file`-Einträge nennen jetzt `haproxy_spop_runtime_config.c`; beide Prüfungen PASS |
| `check-haproxy-common-adoption.py`, `check-repository-architecture.py` | PASS |
| `ci/tools/spdx-headers.py --check`, `ci/tools/new-change-record.py check` | PASS |
| 30 Framework-SPOP-Testdateien mit `ON_DEMAND_TESTS=1`, auf diesem Branch und auf `master` | dieselben 20 Dateien bestehen und dieselben 10 Dateien scheitern auf beiden mit denselben Testfällen |

## Security-Auswirkung

Keine auf das Produktverhalten: Die Funktionsrümpfe sind unverändert. Namen,
die mehrere Module teilen, haben jetzt externe Bindung innerhalb des
Agent-Binaries. Sie werden aus keiner Bibliothek exportiert, und der Agent
lädt keine Plug-ins; die Angriffsfläche wächst dadurch nicht. Die
SPOP-Payload-Decoder behalten ihren Sanitizer-Unit-Test.

## Runtime-Evidence

Kein neuer Host-Traffic. Nativer Selbsttest, Decoder-Unit-Test und
Parser-Fuzzer liefen gegen den Modul-Build (siehe Ausgeführte Befehle).

## Bekannte Einschränkungen

- `haproxy_spop_runtime_internal.h` ist eine breite private Schnittstelle.
  Engere Header pro Modul können folgen, wenn sich die Modulgrenzen gesetzt
  haben.
- `capabilities.json` nennt weiter die Hauptdatei als Runtime-Quelle; sie
  bleibt der Einstiegspunkt.

## Verbleibende Risiken

Eine spätere Änderung kann ein Modul ergänzen, ohne es in
`SPOP_RUNTIME_SOURCES` aufzunehmen. Das Framework lehnt ein solches Layout ab,
und ohne das Modul scheitert das Linken.

## Nicht ausgeführte Prüfungen mit Begründung

- `check-haproxy-c-standards.sh`: lokal ohne provisionierte HAProxy-Header
  blockiert (es braucht Runtime-Downloads und -Builds). Die Einzelkompilierung
  oben deckt die Runtime-Dateien ab; die Pull-Request-CI führt die Prüfung aus.
- Zehn Framework-SPOP-Testdateien scheitern bereits auf `master` mit
  denselben Testfällen. Acht prüfen extrahierte Selbsttests oder Quelltexte,
  die dieses Repository nicht mehr enthält; zwei stammen aus Framework #247
  und warten auf ihren Pull-Request in diesem Repository. Keine hängt mit
  dieser Änderung zusammen.
- Live-HAProxy-Läufe: Die Funktionsrümpfe sind unverändert, und der native
  Selbsttest bestand.

## Finaler Diff- und Review-Status

Der eingegrenzte Diff wurde vor dem Commit Datei für Datei geprüft.
Pull-Request-CI, Review und das Quality Gate von SonarQube Cloud werden am
Pull-Request abgelesen; dieser Record trifft dazu keine Aussage.
