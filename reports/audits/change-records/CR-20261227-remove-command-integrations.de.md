# Change Record: CR-20261227-remove-command-integrations

**Sprache:** [English](CR-20261227-remove-command-integrations.md) | Deutsch

Entfernung der angeforderten Befehlsintegrationen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261227-remove-command-integrations |
| Datum (UTC) | 2026-12-27 |
| Basis-Revision | `e35695dd826a294123a4d02a0d98241082f6f26a` |

## Motivation und Problemstellung

Der Eigentümer verlangte die Entfernung von RTK und Sonar aus Parent und der lokalen Codex-Einrichtung.

## Akzeptanzkriterien

Befehle laufen direkt; aktive Hooks, Workflows, Scanner-Abhängigkeiten und Policy-Anforderungen sind entfernt. Die Parent-Validierung besteht; fremde Änderungen und Repository-Grenzen bleiben erhalten.

## Implementierungsentscheidung und Begründung

Die Integration wird entfernt, statt inaktive Wrapper zu behalten. Historische Nachweise und die Kompatibilität zum gepinnten Framework-Parser bleiben erhalten. Lokale Installationen und Hooks wurden ebenfalls entfernt; diese Host-Änderungen sind nicht Teil dieses Commits.

## Geänderte Dateien

Aktualisiert wurden `.codex/`-Policies, Hooks, Validatoren und Manifeste; Scanner-Workflows, Konfiguration und Abhängigkeiten wurden entfernt; Workflow-Updater sowie EN/DE-README-, Übergabe- und Sicherheitswerkzeug-Dokumentation wurden angepasst. Historische Links zeigen auf die erhaltene Git-Revision.

## Ausgeführte Befehle

Bestanden: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 Tests) und `git diff --check`. Workflow-Lock-/Abdeckungsprüfung und die Prüfung eines gewöhnlichen Action-Updates bestanden offline mit `.venv/bin/python`.

Bestanden: `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 check-bilingual-docs check-doc-links` (zweisprachige Dokumentation, Repository-Pfade und Links). Konfigurations- und Shell-Syntaxprüfungen bestanden.

## Security-Auswirkung

Sonar-Scans und das zugehörige Quality Gate werden auf ausdrücklichen Wunsch entfernt. Unabhängige Scanner, Authentifizierung, Runtime-Isolation und Git-Schutz bleiben erhalten. Keine Zugangsdaten wurden veröffentlicht.

## Runtime-Evidence

Nicht anwendbar: Connector-Produktcode und Runtime-Verhalten bleiben unverändert.

## Bekannte Einschränkungen

Historische Berichte und die Kompatibilitätsreferenz des gepinnten Framework-Parsers bleiben erhalten. Framework und MRTS werden durch diese Aufgabe nicht verändert. Entfernte Branch-Schutzregeln, Dienste und gespeicherte Dienst-Zugangsdaten wurden nicht verändert.

## Verbleibende Risiken

Eine serverseitig vorgeschriebene Prüfung eines entfernten Workflows kann vor einem Merge eine getrennte Änderung der Repository-Einstellungen erfordern. Kein Merge ist autorisiert.

## Nicht ausgeführte Prüfungen mit Begründung

Vollständige Connector-Runtime-Tests und gehostete CI wurden für diese Konfigurationsentfernung nicht ausgeführt. Es wird keine Runtime- oder headgenaue gehostete Abnahme behauptet.

## Finaler Diff- und Review-Status

Der abgegrenzte Diff wurde geprüft. Die Auslieferung beschränkt sich auf eine Aufgabenbranch; die vorherige Framework-Gitlink-Änderung und fremde lokale Dateien bleiben ausgeschlossen.

Die Konfliktlösung integriert `216f0138` (RTK-Entfernung aus `master`), erhält die erweiterte Autorisierungspolicy für direkte Befehle und entfernt die verbleibenden Sonar-Anforderungen. Die Parent-Policy-Hashes werden neu erzeugt.
