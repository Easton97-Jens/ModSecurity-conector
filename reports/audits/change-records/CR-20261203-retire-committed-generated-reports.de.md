# Change Record: CR-20261203-retire-committed-generated-reports

**Sprache:** [English](CR-20261203-retire-committed-generated-reports.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-retire-committed-generated-reports |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `a5e76c3a26fae4b066cc3d0fb93587dce301eaf0` |

## Motivation und Problemstellung

Erzeugte Berichte werden im Parent nicht mehr gehalten, weil sich das
Repository schneller ändert, als ein erzeugter Stand aktuell bleibt
(Review-Punkt B9). Nach #462 waren unter `reports/testing/` noch drei erzeugte
Dateien committet:

- `test-coverage-overview.md` und `.de.md`, markiert mit „Generated file - do
  not edit manually“;
- `runtime-validation-snapshot.json`, ein Laufzeit-Snapshot vom 2026-06-16
  (Commit `614c804`).

## Akzeptanzkriterien

- Die drei Dateien sind entfernt.
- `lint.yml` verlangt `reports/testing/test-coverage-overview.md` nicht mehr.
- `.gitignore` hält alle Generatorausgaben aus Commits heraus:
  `reports/testing/generated/`, `test-coverage-overview{,.de}.md` und
  `runtime-validation-snapshot.json`.
- `reports/README.md` und `.de.md` sagen, dass erzeugte Berichte nicht
  committet werden.
- Der Framework-Check `check-connector-test-matrix.py` besteht weiter: Er
  erzeugt die Matrix in einem privaten Klon und belegt, dass die Erzeugung
  funktioniert.

## Implementierungsentscheidung und Begründung

Nur der Parent ändert sich. Das Framework verträgt die fehlenden Dateien
bereits: `check-response-body-promotion.py` überspringt fehlende Eingaben, der
Case-Matrix-Generator behandelt einen fehlenden Snapshot als „keine
Laufzeitdaten“, und `current_verified_run_id()` fällt auf die Git-Revision
zurück. Der isolierte Matrix-Check erzeugt in einem privaten Klon, ignorierte
Ausgaben erreichen den Quell-Checkout also nie. Das Konfigurationsinventar
`reports/connector-configuration-inventory.json` bleibt: Es wird aus dem
Quellcode abgeleitet und in der CI auf Parität geprüft und kann daher nicht
veralten. Die historische lighttpd-Falldatei bleibt, weil das aktive Inventar
sie bindet.

## Geänderte Dateien

- `.github/workflows/lint.yml`
- `.gitignore`
- `reports/README.md`
- `reports/README.de.md`
- `reports/testing/test-coverage-overview.md` (entfernt)
- `reports/testing/test-coverage-overview.de.md` (entfernt)
- `reports/testing/runtime-validation-snapshot.json` (entfernt)
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.md`
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `git grep` nach beiden Dateinamen in Parent und Framework | nur `lint.yml` sowie Framework-Generatoren und -Checks verweisen darauf; keine Inventarbindung |
| `git check-ignore -v` auf die drei Ausgabepfade | von den neuen Regeln erfasst |
| `check-connector-test-matrix.py` gegen diesen Branch mit Framework `8d5e7025` (aktueller Pin) und `98937062` (master) | beide PASS: Erzeugung, Frische, stabile Ausgaben, unveränderte Quell-Checkouts |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `git diff --check` | bestanden |

## Security-Auswirkung

Keine. Kein Laufzeit- oder Connector-Code ändert sich.

## Runtime-Evidence

Keine; keine Laufzeitaussage ändert sich. Der entfernte Snapshot war
historisch.

## Bekannte Einschränkungen

Die Framework-Generatoren schreiben bei einem lokalen Lauf weiterhin
standardmäßig nach `reports/testing/`; `.gitignore` hält diese Ausgaben aus
Commits heraus.

## Verbleibende Risiken

Ein neuer Generator-Ausgabepfad außerhalb der ignorierten Pfade erschiene als
untracked und könnte versehentlich committet werden.

## Nicht ausgeführte Prüfungen mit Begründung

Kein Host-Lauf; die Änderung entfernt nur Dokumentationsartefakte.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit geprüft. Pull-Request-CI,
Review und SonarQube-Cloud-Quality-Gate werden am Pull Request ausgelesen.
