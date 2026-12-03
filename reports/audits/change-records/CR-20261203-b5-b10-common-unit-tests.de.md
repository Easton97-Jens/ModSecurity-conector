# Change Record: CR-20261203-b5-b10-common-unit-tests

**Sprache:** [English](CR-20261203-b5-b10-common-unit-tests.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-b5-b10-common-unit-tests |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `b409eb5e7519b3ca5c50f6a2f43ac63e9e395ee3` |

## Motivation und Problemstellung

Review-Punkt B5 hat eine Warnzeile und zwei Ablehnungszähler für eine
erschöpfte Response-Companion-Registry ergänzt (#479), aber kein Test füllt die
Registry und prüft sie. Review-Punkt B10 verlangte neben den Fuzzern
Unit-Tests der Request-Parser; der Common-Autorisierungs-Request-Parser war nur
durch Fuzzing abgedeckt (Framework #218, Parent #484).

## Akzeptanzkriterien

- `common/tests/runtime_companion_capacity_test.c` füllt eine Registry über
  die öffentliche Runtime-API bis zur Pending-Grenze (64) und zur Gesamtgrenze
  (128). Jede abgelehnte Übergabe erhöht genau einen Zähler, behält die
  lebenden Einträge und schreibt genau eine begrenzte Warnzeile mit dem exakt
  erwarteten Text.
- `common/tests/http_authorization_request_test.c` führt 30 Tabellenfälle
  durch die statische Parser-Kette von
  `common/runtime/http_authorization_service.c`: Request-Line, Header-Syntax,
  Body-Framing, URI-Override, doppelte Sicherheits-Header und Host. Jeder Fall
  nennt die Stufe, die ihn ablehnen muss, oder keine.
- `make test-common-unit` baut beide Tests gegen die gepinnte libModSecurity
  als normalen und als ASan-/UBSan-Build; jeder Fehler und jeder
  Sanitizer-Bericht lässt den Lauf scheitern. Ausgaben bleiben außerhalb des
  Checkouts.
- Der bestehende Job `common-runtime-concurrency.yml:runtime-concurrency`
  führt das Target vor dem Benchmark aus.
- Jeder Test scheitert, wenn das geschützte Verhalten entfernt wird
  (Mutationsprüfung).

## Implementierungsentscheidung und Begründung

- Die Tests liegen wie für B10 entschieden im Parent neben dem B1-Harness;
  die Fuzzer bleiben im Framework.
- Der Parser-Test bindet die Service-Quelle über ein literales relatives
  `#include` ein, sodass die statischen Parser-Funktionen unverändert laufen.
  Der Framework-Fuzzer nutzt stattdessen ein `AUTH_SOURCE`-Makro; der
  Common-Architektur-Check lehnt nicht literale Include-Operanden unter
  `common/` ab.
- Der Kapazitätstest nutzt ein testlokales Transaktionsprofil und ein privates
  Arbeitsverzeichnis. Er fängt stderr über `dup2` ab, um die Warnzeile zu
  vergleichen.
- Ein neuer Schritt im bestehenden Job nutzt dessen libModSecurity-
  Bereitstellung mit. Das Framework hält nur die Job-Identität fest, daher ist
  keine Framework-Änderung nötig.

## Geänderte Dateien

- `.github/workflows/common-runtime-concurrency.yml`
- `Makefile`
- `common/README.md`
- `common/README.de.md`
- `common/tests/run-unit-tests.sh`
- `common/tests/runtime_companion_capacity_test.c`
- `common/tests/http_authorization_request_test.c`
- `reports/audits/change-records/CR-20261203-b5-b10-common-unit-tests.md`
- `reports/audits/change-records/CR-20261203-b5-b10-common-unit-tests.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `sh common/tests/run-unit-tests.sh` mit dem gepinnten libModSecurity-Präfix, GCC 15.2 | PASS: beide Tests im normalen und im ASan-/UBSan-Build |
| `nm` auf das ASan-Parser-Binary | ASan- und UBSan-Laufzeitsymbole vorhanden |
| Kapazitätstest gegen zwei Mutanten von `msconnector_runtime.c` (Warnzeile unterdrückt, Gesamtzähler nicht erhöht) | beide scheitern |
| Parser-Test gegen drei Mutanten von `http_authorization_service.c` (URI-Override ohne führenden Schrägstrich, Chunked-Framing akzeptiert, doppelter Host akzeptiert) | alle scheitern (1, 2 und 1 Fälle) |
| `make test-common-unit` | PASS (gleiches Ergebnis über das Make-Target) |
| `make check-repository-architecture`, `check-common-security-contract`, `check-ci-security-contract` | bestanden; ein erster Lauf lehnte das nicht literale `#include AUTH_SOURCE` ab, behoben mit dem literalen Include |
| `shellcheck` auf den Runner, `actionlint` auf den Workflow | keine Befunde |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `git diff --check` | bestanden |

Die Mutanten wurden mit `-Wno-error=unused-function` gebaut, weil der
Chunked-Mutant eine Hilfsfunktion unbenutzt lässt.

## Security-Auswirkung

Keine auf das Produktverhalten. Der Parser-Test hält fail-closed-Ablehnungen
von Request-Smuggling-Formen fest (widersprüchliches oder nicht unterstütztes
Framing, doppelter Host, nicht vertrauenswürdiger URI-Override); der
Kapazitätstest hält die B5-Diagnose fest.

## Runtime-Evidence

Lokale Common-Runtime und Parser-Code mit der echten libModSecurity, kein
Host-, Connector- oder CRS-Verkehr.

## Bekannte Einschränkungen

- Der Parser-Test deckt nur den Common-Autorisierungs-Parser ab. Unit-Tests
  für das Traefik-Engine-Protokoll, die HAProxy-SPOP-Payload und weitere
  Runtime-Pfade bleiben unter B10 offen.
- Die Kapazitätsgrenzen sind Konstanten zur Übersetzungszeit; eine
  konfigurierbare Kapazität (B5) ist nicht Teil dieser Änderung.

## Verbleibende Risiken

Eine Parser-Änderung, die die 30 Fälle grün lässt, kann das Verhalten für
Eingaben außerhalb der Tabelle ändern; diesen Raum decken die Fuzzer ab.

## Nicht ausgeführte Prüfungen mit Begründung

- Der Workflow-Schritt lief noch nicht auf GitHub; er läuft an diesem Pull
  Request.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
Pull-Request-CI, Review und das SonarQube-Cloud-Quality-Gate werden am Pull
Request ausgelesen; dieser Record trifft dazu keine Aussage.
