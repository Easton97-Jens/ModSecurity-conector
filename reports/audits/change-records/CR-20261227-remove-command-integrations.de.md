# Change Record: CR-20261227-remove-command-integrations

**Sprache:** [English](CR-20261227-remove-command-integrations.md) | Deutsch

Entfernung der angeforderten Befehlsintegrationen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261227-remove-command-integrations |
| Datum (UTC) | 2026-12-27 |
| Basis-Revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation und Problemstellung

Der Eigentümer verlangte die Entfernung von RTK und Sonar aus Parent und der lokalen Codex-Einrichtung.

## Akzeptanzkriterien

Befehle laufen direkt; aktive Hooks, Workflows, Scanner-Abhängigkeiten und Policy-Anforderungen sind entfernt. Die Parent-Validierung besteht; fremde Änderungen und Repository-Grenzen bleiben erhalten.

## Implementierungsentscheidung und Begründung

Die Integration wird entfernt, statt inaktive Wrapper zu behalten. Historische Nachweise und die Kompatibilität zum gepinnten Framework-Parser bleiben erhalten. Lokale Installationen und Hooks wurden ebenfalls entfernt; diese Host-Änderungen sind nicht Teil dieses Commits.

## Geänderte Dateien

Aktualisiert wurden `.codex/`-Policies, Hooks, Validatoren und Manifeste; Scanner-Workflows, Konfiguration und Abhängigkeiten wurden entfernt; Workflow-Updater sowie EN/DE-README-, Übergabe- und Sicherheitswerkzeug-Dokumentation wurden angepasst. Historische Links zeigen auf die erhaltene Git-Revision.

## Ausgeführte Befehle

Bestanden: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 Tests) und `git diff --check`. Workflow-Lock-/Abdeckungsprüfung und die Prüfung eines gewöhnlichen Action-Updates bestanden offline mit `/root/git/ModSecurity-conector/.venv/bin/python`.

Bestanden: direkter Aufruf von `check-bilingual-docs.py`, `check-repository-path-references.py` und `check-doc-links.py` aus dem exakt gepinnten Framework `6e59c96982bc70762449f26f5a32d9731c0d2843`, lokal für die Prüfung exportiert. Python-, TOML- und Hook-JSON-Syntax bestanden. Keine Toolchain- oder Abhängigkeitsinstallation.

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

Branch-Umfang: `ModSecurity-conectoren`. Go-Updater, Go-Dependabot-Inventar und Policy-Daten der sechs Connectoren bleiben erhalten. Keine Änderungen an Produktquellen oder Framework-Gitlink.

Paralleles RTK-Basisupdate `a8f490b7` (#625) integriert; dessen erweiterte Befehlspolicy und historische Befehlskorrekturen bleiben erhalten. Die Sonar-Entfernung bleibt Teil dieses PRs.
