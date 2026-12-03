# Change Record: CR-20261202-b10-parser-fuzz-ci

**Sprache:** [English](CR-20261202-b10-parser-fuzz-ci.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-b10-parser-fuzz-ci |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Review-Punkt B10 verlangte Fuzzer für die SPOP-Payloads, das
Traefik-Engine-Protokoll und den HTTP-Parser der Autorisierung sowie einen
täglichen Lauf des Header-Fuzzers. Den täglichen Header-Fuzz-Lauf gibt es seit
#476. Framework #218 ergänzt die drei Parser-Targets; diese Änderung führt sie
täglich in der Parent-CI aus und dokumentiert beide Fuzz-Targets.

## Akzeptanzkriterien

- `fuzz-common.yml` hat einen zweiten Job `connector-parser-fuzz`, der:
  1. das kanonische Python mit `check-latest: false` einrichtet und den
     Interpreter-Vertrag prüft;
  2. `make setup-dev` ausführt;
  3. die gepinnte libModSecurity mit `make prepare-runtime-components`
     bereitstellt;
  4. `make check-connector-parser-fuzz` mit `ON_DEMAND_TESTS=1` und
     `FUZZ_SECONDS=60` ausführt.
- Der Job läuft im bestehenden täglichen Zeitplan und manuell, mit Leserechten
  und einem Timeout von 60 Minuten.
- `docs/testing-and-evidence.md` und `.de.md` nennen beide Fuzz-Targets, die
  libModSecurity-Voraussetzung und die Ergebnisgrenze.

## Implementierungsentscheidung und Begründung

- Die Provisioning-Schritte entsprechen `common-runtime-concurrency.yml` (#482)
  und der Framework-Action: Standard-Laufwurzel, Snapshot sowie
  `ALLOW_RUNTIME_BUILDS`/`ALLOW_RUNTIME_DOWNLOADS`.
- Der Workflow heißt jetzt „Common and connector parser fuzzing“. Der
  bestehende Header-Fuzz-Job bleibt unverändert.
- Die Fehlerausgabe zeigt nur die Zusammenfassungszeilen des Runners und die
  Sanitizer-Zeilen `ERROR`/`SUMMARY`. Das vollständige Log bleibt im
  temporären Verzeichnis des Laufs.

## Geänderte Dateien

- `.github/workflows/fuzz-common.yml`
- `docs/testing-and-evidence.md`
- `docs/testing-and-evidence.de.md`
- `reports/audits/change-records/CR-20261202-b10-parser-fuzz-ci.md`
- `reports/audits/change-records/CR-20261202-b10-parser-fuzz-ci.de.md`

## Ausgeführte Befehle

Run-ID `b10-parser-fuzz-ci-20261202`, Framework `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654`.

| Befehl | Ergebnis |
| --- | --- |
| `make check-connector-parser-fuzz ON_DEMAND_TESTS=1 FUZZ_SECONDS=20` mit `TEST_ROOT` auf Framework #218 (Lauf `b10-fuzzers-20261202`) | für alle drei Targets bestanden |
| `rtk make check-ci-security-contract` | bestanden |
| `lint_workflows.py` (actionlint + ShellCheck), `zizmor --offline .github/workflows/fuzz-common.yml` | bestanden, keine Befunde |
| `run-active-tests.py` mit den `lint.yml`-Gruppen | bestanden |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | bestanden |

## Security-Auswirkung

Keine auf das Produktverhalten. Der Job ergänzt tägliches, sanitizer-gestütztes
Fuzzing von drei netzseitigen Parsern. Die Rechte bleiben `contents: read`, und
der Checkout speichert keine Zugangsdaten.

## Runtime-Evidence

Keine aus diesem Repository. Die lokale Fuzz-Evidence steht in Framework #218.

## Bekannte Einschränkungen

- Der neue Job braucht den Pin von Framework #218 und #215. Bis dahin scheitert
  er bei seinem geplanten Lauf, weil das Target und der Python-Job-Eintrag
  fehlen. Die Pull-Request-CI führt diesen Workflow nicht aus.
- Jeder Lauf baut libModSecurity.

## Verbleibende Risiken

Kurze Kampagnen (60 s pro Target und Tag) können tiefe Parser-Fehler übersehen.

## Nicht ausgeführte Prüfungen mit Begründung

- Der Job lief noch nicht auf GitHub, weil er vom Framework-Pin abhängt.
- `check-python-version-contract` listet den Job erst, wenn Framework #215
  gepinnt ist.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft. CI,
Review und das Quality Gate von SonarQube Cloud werden am Pull Request
ausgelesen; dieser Record trifft dazu keine Aussage.
