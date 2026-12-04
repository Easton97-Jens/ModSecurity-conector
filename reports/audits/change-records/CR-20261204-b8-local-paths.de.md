# Change Record: CR-20261204-b8-local-paths

**Sprache:** [English](CR-20261204-b8-local-paths.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261204-b8-local-paths |
| Datum (UTC) | 2026-12-04 |
| Basis-Revision | `017ba7ff6c94a99f6de7ee336976613bd44bda01` |

## Motivation und Problemstellung

Review-Punkt B8 (Rest): `AGENTS.md` und die versionierten `.codex/`-Policies
nannten noch Maschinenpfade eines Arbeitsplatzes, etwa den Parent-Checkout
unter `/root/git/` und eine Skill-Datei unter `/root/.agents/`. Das ist
harmlos, verrät aber die Arbeitsumgebung und stimmt auf keinem anderen
Rechner.

## Akzeptanzkriterien

- `AGENTS.md`, `.codex/context/` und `.codex/bin/` nennen keinen absoluten
  Arbeitsplatzpfad. Sie verweisen auf die Variablen, die die lokale,
  unversionierte `.codex/config.toml` exportiert (`CONNECTOR_ROOT`,
  `CODEX_PROJECT_STATE`, `CODEX_RUN_ROOT`), oder auf einen Pfad relativ zum
  Home-Verzeichnis (`~/.agents/...`).
- Die AI-Übergabe (EN/DE) nennt ihr Rohergebnis-Verzeichnis relativ zu
  `CODEX_RUN_ROOT`.
- `validate-v32-structure.py` verlangt weiter den Skill-Verweis in
  `AGENTS.md` und `task-workflow.md` und lehnt weiter die alte
  Laufzeit-Wurzel ab, jetzt unter jedem Elternverzeichnis.
- Der Parent-Vererbungskatalog und die Vorlagen für Framework und MRTS tragen
  die Digests der geänderten Policies; `validate-codex-inheritance.py --check
  --repository parent` besteht.

## Implementierungsentscheidung und Begründung

- Die Variablen gibt es bereits in der lokalen `.codex/config.toml`; die
  Policies nennen jetzt die Variable statt ihres Werts, sodass der Text auch
  stimmt, wenn Checkout oder Aufgaben-Wurzel umziehen.
- `~/.agents/...` zeigt für den aktuellen Benutzer auf dieselbe Datei und
  nennt das Konto nicht.
- Die Altlast-Prüfung traf die alte Laufzeit-Wurzel nur unter einem festen
  Checkout-Elternverzeichnis. Sie trifft jetzt ein `.codex-runtime`-
  Verzeichnis unter jedem Elternverzeichnis; keine versionierte Datei enthält
  einen solchen Pfad. Das Literal bleibt geteilt, damit der Validator sich
  nicht selbst meldet.
- Die Digests wurden mit `.codex/bin/update-codex-inheritance.py`
  aktualisiert (Probelauf, dann `--write`), nach einem gitleaks-Scan der
  ausgewählten Dateien, wie der Updater es verlangt. Das behebt auch den
  veralteten Digest von `PARENT-FRAMEWORK-ORCHESTRATION`, den `master` schon
  hatte.
- Nicht geändert: `docs/testing-and-evidence.md` (EN/DE) und
  `NATIVE_CI_ROOT` in `sonar-native-security.yml` nennen
  `/var/tmp/codex/ModSecurity-conector`, weil Framework-Harnesses und der
  native Sonar-Build diese Wurzel im Code verlangen; der Text beschreibt eine
  erzwungene Vorgabe. Historische Evidenz unter `reports/audits/` und
  `reports/testing/` sowie frühere Change-Records behalten die Pfade, die sie
  aufgezeichnet haben.

## Geänderte Dateien

- `AGENTS.md`
- `.codex/bin/validate-v32-structure.py`
- `.codex/context/framework-orchestration.md`
- `.codex/context/resources-and-storage.md`
- `.codex/context/security-runtime-preflight.md`
- `.codex/context/task-workflow.md`
- `.codex/inheritance-manifest.toml`
- `.codex/inheritance-templates/framework-inheritance-manifest.toml`
- `.codex/inheritance-templates/mrts-inheritance-manifest.toml`
- `docs/AI-HANDOFF.md`
- `docs/AI-HANDOFF.de.md`
- `reports/audits/change-records/CR-20261204-b8-local-paths.md`
- `reports/audits/change-records/CR-20261204-b8-local-paths.de.md`

## Ausgeführte Befehle

- `.venv/bin/python -P .codex/bin/validate-codex-inheritance.py --check
  --repository parent`: bestanden (auf der Basis-Revision meldete es den
  veralteten Digest von `PARENT-FRAMEWORK-ORCHESTRATION`). Mit `--all` meldet
  das Framework-Manifest die drei alten Parent-Digests, und das
  MRTS-Manifest fehlt (siehe Bekannte Einschränkungen).
- `.venv/bin/python -P .codex/bin/validate-v32-structure.py`: bestanden. Eine
  Probedatei mit einem `.codex-runtime`-Pfad unter einem anderen
  Elternverzeichnis wurde abgelehnt und danach entfernt.
- `python -m unittest test_update_codex_inheritance` in `.codex/tests`:
  22 Tests bestanden.
- `make check-bilingual-docs check-doc-links check-repository-architecture
  check-ci-security-contract check-runtime-path-policy`: bestanden.
- `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check`,
  `git diff --check`: bestanden.
- gitleaks auf jede geänderte Datei vor dem Digest-Update und auf den
  Staged-Diff: keine Funde.

## Security-Auswirkung

Weniger Offenlegung der lokalen Umgebung in versionierten Dateien. Keine
Änderung an Produktcode, CI-Berechtigungen oder Sicherheitsprüfungen.

## Runtime-Evidence

Keine; Änderung an Dokumentation, Policies und lokalem Validator.

## Bekannte Einschränkungen

- Das eigene `.codex/inheritance-manifest.toml` des Frameworks hält noch die
  alten Parent-Digests der drei vererbten Policies (einer war auf `master`
  schon veraltet); ein eigener Framework-Pull-Request aktualisiert sie.
- Das MRTS-Vererbungsmanifest fehlt; das ist älter als diese Änderung und
  braucht MRTS-Arbeit, die eine ausdrückliche MRTS-Auswahl erfordert.

## Verbleibende Risiken

Ein Werkzeug, das die literalen Pfade aus diesen Policies liest, fände jetzt
Variablennamen; kein versioniertes Werkzeug tut das.

## Nicht ausgeführte Prüfungen mit Begründung

- Kein Workflow führt die Vererbungs-Validatoren aus; sie liefen lokal.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull-Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
Pull-Request-CI, Review und das SonarQube-Cloud-Quality-Gate werden am
Pull-Request abgelesen; dieser Record trifft dazu keine Aussage.
