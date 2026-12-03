# Change Record: CR-20261203-report-retention-context

**Sprache:** [English](CR-20261203-report-retention-context.md) | Deutsch


## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-report-retention-context |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `45a475c09657c8d25745654b9d435843767cc555` |

## Motivation und Problemstellung

Die lokalen Berichtsregeln gehören in den versionierten Agentenkontext. Ein frischer Checkout braucht eine feste Quelle für das Limit pro PR und die Archivierung nach sieben Tagen.

## Akzeptanzkriterien

- Berichtsaufgaben über Kontextindex und `AGENTS.md` zur kanonischen Richtlinie leiten.
- Pro PR einen aktiven lokalen Bericht aktualisieren. Pro PR höchstens einen versionierten EN/DE Change Record zulassen.
- Mehr als sieben Tage nach der letzten Änderung archivieren und den Zugriff auf den Bericht erhalten. Pfade beibehalten, die aktive Prüfungen lesen.

## Implementierungsentscheidung und Begründung

Die bestehende Parent-Richtlinie für Dokumentation und Nachvollziehbarkeit verwenden. Den Richtlinientext aus Parent #491 übernehmen, damit der Digest zu Framework #225 passt. Die öffentliche EN/DE-Anleitung auf die letzte Änderung als Fristbeginn abstimmen. Den Katalog-Digest der aktuellen SonarQube-Richtlinie aktualisieren, weil dieselbe Framework-Revision ihn pinnt.

## Geänderte Dateien

- `.codex/context/documentation-and-traceability.md`
- `.codex/context/index.md`
- `.codex/inheritance-manifest.toml`
- `AGENTS.md`
- `docs/change-traceability.md`
- `docs/change-traceability.de.md`
- `reports/README.md`
- `reports/README.de.md`
- `reports/audits/change-records/CR-20261203-report-retention-context.md`
- `reports/audits/change-records/CR-20261203-report-retention-context.de.md`

## Ausgeführte Befehle

- `rtk bypass python3 .codex/bin/validate-codex-inheritance.py --check --repository parent --json` bestanden.
- `rtk bypass python3 .codex/bin/validate-codex-inheritance.py --check --repository framework --json` mit Framework `3d7ac066` bestanden. Beim aktuellen Gitlink `865c3bee` meldete die Prüfung die zwei erwarteten Digest-Abweichungen.
- `rtk bypass make -j2 PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 check-bilingual-docs check-doc-links` mit `FRAMEWORK_ROOT` zum gepinnten Checkout und `PYTHONDONTWRITEBYTECODE=1` bestanden.
- `rtk bypass python3 -P ci/tools/new-change-record.py check` mit dem gepinnten Framework-Python-Kontext bestanden.
- `rtk bypass git diff --check` bestanden.

## Security-Auswirkung

Die Änderung regelt die Aufbewahrung bereinigter Berichte. Die SonarQube-Richtliniendatei und die CI-Sicherheitsworkflows behalten ihren bisherigen Inhalt.

## Runtime-Evidence

Laufzeitnachweise liegen außerhalb dieses Auftrags für Agentenanweisungen und Dokumentation.

## Bekannte Einschränkungen

Agenten wenden die Regel bei Berichtsaufgaben an. Der Patch führt keine Archivierung durch und ergänzt keine Durchsetzung der Aufbewahrung in CI.

## Verbleibende Risiken

Parent #493 enthält den Framework-Gitlink und die Workflow-Pins für die Prüfung geerbter Richtlinien-Digests auf `master`. Parent #491 enthält dieselben Richtlinienabsätze und behandelt zusätzlich erzeugte Berichte.

## Nicht ausgeführte Prüfungen mit Begründung

Connector-Builds und Laufzeittests waren für die geänderten Dateien nicht anwendbar. Der Nutzer hat den lokalen Sonar-Secrets-Scan für diese Berichtsrichtlinie ausgesetzt.

## Finaler Diff- und Review-Status

Die Änderungen betreffen Agentenanweisungen, Katalog-Digests, die leserorientierte EN/DE-Dokumentation und diesen EN/DE Change Record. Der Branch ist für die Prüfung als Draft-PR vorgesehen.
