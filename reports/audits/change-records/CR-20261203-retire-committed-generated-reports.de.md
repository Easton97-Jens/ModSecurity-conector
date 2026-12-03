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

Pull Requests fügten außerdem mehrere Berichte zu `reports/` hinzu (bis zu 54
Dateien in einem Pull Request, mehrere Change Records in #462, #468 und #472),
und Records blieben nach ihrer Ablösung im Baum.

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
- `reports/README.md`, `.de.md` und `AGENTS.md` legen zwei Regeln fest: Ein
  Pull Request fügt höchstens einen Bericht hinzu, seinen EN/DE-Change-Record, und
  aktualisiert ihn bei späteren Commits; ein Bericht, dessen letzte Änderung
  auf `master` länger als sieben Tage zurückliegt, wird aus dem Baum entfernt,
  ausgenommen Dateien, die aktive Checks lesen.
- Der Change-Record-Index listet keine Records, daher ändern Pull Requests ihn
  nicht; er nennt die Archiv-Revision jedes entfernten Records.
- `20261109-02-private-sonar-callers`, zuletzt geändert am 2026-11-15, ist
  archiviert.
- Die kanonische Agent-Richtlinie
  `.codex/context/documentation-and-traceability.md`, die Codex und Claude über
  `AGENTS.md` lesen, enthält dieselbe Regel und eine Regel für lokale
  Aufgabenberichte in `.codex/Analyse/` und `.codex/reports/`: ein Bericht pro
  Pull Request, bei späteren Läufen aktualisiert, nach sieben Tagen archiviert.
- Der Parent-Katalog `.codex/inheritance-manifest.toml` führt den neuen
  Richtlinien-Digest und korrigiert den Digest von `PARENT-SONARQUBE-POLICY`,
  den #476 veraltet ließ. Framework #225 (`3d7ac066`, zuerst gemergt) erbt
  beide Digests. Der Parent-Pin folgt über den üblichen Bot-Pull-Request von
  `update-submodules.yml`, der auch die 28 `uses:`-Referenzen der Workflows
  nachzieht.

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

Die Sieben-Tage-Regel nutzt das Datum der letzten Änderung auf `master`, das
Git für jede Datei festhält. Betroffen sind derzeit nur Change Records:
`current/`, das Konfigurationsinventar, das Architektur- und Evidence-Audit und
die historischen Audit-Eingaben lesen aktive Checks. Entfernte Records folgen
der Konvention aus #462 und bleiben über einen Revisionslink erreichbar.

## Geänderte Dateien

- `.github/workflows/lint.yml`
- `.gitignore`
- `.codex/context/documentation-and-traceability.md`
- `.codex/inheritance-manifest.toml`
- `AGENTS.md`
- `reports/README.md`
- `reports/README.de.md`
- `reports/testing/test-coverage-overview.md` (entfernt)
- `reports/testing/test-coverage-overview.de.md` (entfernt)
- `reports/testing/runtime-validation-snapshot.json` (entfernt)
- `reports/audits/change-records/README.md`
- `reports/audits/change-records/README.de.md`
- `reports/audits/change-records/20261109-02-private-sonar-callers.md` (archiviert)
- `reports/audits/change-records/20261109-02-private-sonar-callers.de.md` (archiviert)
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.md`
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.de.md`

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| `git grep` nach beiden Dateinamen in Parent und Framework | nur `lint.yml` sowie Framework-Generatoren und -Checks verweisen darauf; keine Inventarbindung |
| `git check-ignore -v` auf die drei Ausgabepfade | von den neuen Regeln erfasst |
| `git log -1 --format=%cs` für jede Datei unter `reports/` | älter als sieben Tage: die drei entfernten erzeugten Dateien, `20261109-02-private-sonar-callers` und Dateien, die aktive Checks lesen |
| `.codex/bin/validate-codex-inheritance.py --check --repository parent` | OK; vor der Änderung meldete es den veralteten Digest von `PARENT-SONARQUBE-POLICY` |
| Einträge `[[inherit]]` von Framework #225 gegen diesen Parent-Katalog | 21 Einträge, 0 Abweichungen |
| CI mit nur dem Gitlink auf `3d7ac066` (`6f957635`) | 28 Checks rot: die `uses:`-Referenzen der Workflows nannten noch `865c3bee`; der Pin wurde wieder aus diesem Pull Request genommen |
| `git grep` nach `20261109-02-private-sonar-callers` und `architecture-and-evidence` | der Record wird nirgends referenziert; das Audit liest der Framework-Apache-Adoption-Check, es bleibt |
| `check-connector-test-matrix.py` gegen diesen Branch mit Framework `8d5e7025` (aktueller Pin) und `98937062` (master) | beide PASS: Erzeugung, Frische, stabile Ausgaben, unveränderte Quell-Checkouts |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `make lint`, `git diff --check` (nach der Regeländerung, auf `4becf4d3` mit Framework `865c3bee`) | bestanden |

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
