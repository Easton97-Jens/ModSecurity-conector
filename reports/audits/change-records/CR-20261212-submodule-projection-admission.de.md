# Change Record: CR-20261212-submodule-projection-admission

**Sprache:** [English](CR-20261212-submodule-projection-admission.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-submodule-projection-admission |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `fcd6874aeab39505df91b6f0d6ada62d02e3e2de` |

## Motivation und Problemstellung

Der offizielle `Update submodules`-Lauf `48984384538` bestand den Kandidaten-Quick-Check, scheiterte aber beim Versiegeln der projizierten Dokumente: Der bestehende vertrauenswürdige Namespace ruft den Parent-Generator nur mit `--check` auf, sodass `/external/submodule-docs` fehlt. Der neue Parent-Workflow wies die fehlende Übergabe der drei Dateien korrekt zurück. Ein späterer Pin benötigt den passenden Erzeuger- und Seal-Vertrag. PR #541 wurde danach aus einem älteren Updater-Lauf gemergt und prüft das neue Seal nicht.

## Akzeptanzkriterien

Ein einfaches `--check` darf genau die drei registrierten Dokumente ausschließlich im vorhandenen nicht privilegierten Validator-Namespace mit `/source` und `/external` projizieren. Das gewöhnliche Host-`--check`, explizit unzulässige Projektionsaufrufe, veraltete übrige Ausgaben und die unveränderten Seal-Prüfungen müssen ihr Verhalten behalten. Der offizielle Workflow muss danach den Pin-PR erzeugen und prüfen.

## Implementierungsentscheidung und Begründung

Der Parent-Generator verwendet seine bestehenden Projektionsbedingungen sowohl zur Erkennung des exakten Validator-Kontexts als auch zur Ablehnung expliziter Aufrufe außerhalb davon. In diesem Kontext wählt ein einfaches `--check` `/external/submodule-docs`; der vorhandene `project_outputs`-Pfad prüft weiterhin alle 21 Renderer-Ausgaben und schreibt nur die drei registrierten Dateien. Weder vertrauenswürdiges Framework-Programm noch Publisher, Dokument-Allowlist oder Seal-Validator werden geändert.

## Geänderte Dateien

- `ci/tools/generate-connector-config-reference.py`
- Dieses Change Record und sein englisches Gegenstück

## Ausgeführte Befehle

Die Kompilierung mit gepinntem Python 3.15.2 bestand. Gezielte Zulassungsproben bestanden einen erlaubten Kontext und sieben abgewiesene Varianten; eine Generator-Einstiegsprobe bestand implizite Projektion, gewöhnliches Prüfverhalten und die Ablehnung eines explizit unzulässigen Aufrufs. `make check-connector-config-reference`, `make check-bilingual-docs`, `make check-doc-links` und `git diff --check` bestanden. Die erste Einstiegsprobe erwartete einen falschen Exit-Code für die Ablehnung; die korrigierte Assertion bestand ohne Produktcodeänderung.

## Security-Auswirkung

Der implizite Pfad wird nur gewählt, wenn die bestehenden Bedingungen für nicht privilegierte UID, kanonische Quell- und Zielpfade, Arbeitsverzeichnis und Validator-Umgebung vollständig erfüllt sind. Die ursprünglichen Projektions- und Seal-Prüfungen bleiben wirksam. Durch diese Änderung führt kein Prozess mit Publisher-Token Kandidatencode aus.

## Runtime-Evidence

Die Änderung betrifft nur die Dokumentübergabe des Updaters. Sie ändert kein Apache-Laufzeitverhalten; der erneute offizielle Updater-Lauf muss die Ende-zu-Ende-Übergabe belegen.

## Bekannte Einschränkungen

Die lokalen Proben prüfen Zulassung und Aufrufpfad mit einem Stub-Renderer. Der echte private Namespace und das Artefakt-Seal müssen nach Integration dieses Parent-Fixes vom offiziellen Workflow ausgeführt werden.

## Verbleibende Risiken

Der reparierte Workflow, der aktualisierte Pin-PR sowie dessen aktuelle CI und SonarQube-Cloud-Gate sind noch zu prüfen.

## Nicht ausgeführte Prüfungen mit Begründung

Der offizielle gehostete Updater und die Pin-PR-Prüfungen benötigen diesen Fix auf Parent-`master` und können nicht gegen den ungemergten Zweig laufen.

## Finaler Diff- und Review-Status

Der gezielte Quelltext-Diff und die lokalen Proben sind geprüft. PR-Prüfungen und Master-Integration stehen noch aus.
