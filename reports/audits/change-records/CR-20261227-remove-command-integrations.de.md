# Change Record: CR-20261227-remove-command-integrations

**Sprache:** [English](CR-20261227-remove-command-integrations.md) | Deutsch

Entfernung der angeforderten Befehlsintegrationen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261227-remove-command-integrations |
| Datum (UTC) | 2026-12-27 |
| Basis-Revision | `fc1fe1e27729d2a60496c42d3ed97a11ef0ec9ab` |

## Motivation und Problemstellung

Der Eigentümer verlangte die RTK- und Sonar-Entfernung auch auf `rust`. Es werden ausschließlich die angeforderten Integrationsänderungen auf diese Branch übertragen.

## Akzeptanzkriterien

Befehle laufen direkt; aktive Hooks, Workflows, Scanner-Abhängigkeiten und Policy-Anforderungen sind entfernt. Rust-/Go-Quellen, vorhandenes Workflow-Inventar, gomod-Dependabot-Einträge und Git-Pins bleiben unverändert.

## Implementierungsentscheidung und Begründung

Die abgegrenzte Entfernung wird ohne fremde master-Änderungen übertragen. Übergabe, Connector-Abdeckung und Workflow-Inventar der rust-Branch bleiben erhalten. Historische Nachweise und die Kompatibilität zum gepinnten Framework-Parser bleiben bestehen. Die lokalen Werkzeuge wurden bereits in der vorangehenden Aufgabe deinstalliert.

## Geänderte Dateien

Aktualisiert wurden `.codex/`-Policies, Hooks, Validatoren und Manifeste; Scanner-Workflows, Konfiguration und Abhängigkeiten wurden entfernt; Workflow-Updater sowie EN/DE-README-, Übergabe- und Sicherheitswerkzeug-Dokumentation wurden angepasst. Historische Artefaktlinks zeigen auf die erhaltene Git-Basisrevision von rust.

## Ausgeführte Befehle

Bestanden: `python3 -B .codex/bin/validate-v32-structure.py`, `python3 -B .codex/bin/validate-codex-inheritance.py --check --repository parent --json`, `python3 -B ci/tools/test-reviewed-nginx-transition.py` (3 Tests) und `git diff --cached --check`. Offline-Updater-Lock/Abdeckung, gewöhnliches Action-Update, erhaltene gomod-Dependabot-Einträge und YAML-/TOML-/JSON-/Python-Syntaxprüfungen bestanden mit dem vorhandenen Validierungsinterpreter.

Die gepinnten Dokumentationsprüfer `check-bilingual-docs.py`, `check-repository-path-references.py` und `check-doc-links.py` bestanden mit explizitem `CONNECTOR_ROOT`, `CONNECTOR_REVISION`, `TEST_ROOT` und `PYTHONPATH`.

## Security-Auswirkung

Sonar-Scans und das zugehörige Quality Gate werden auf ausdrücklichen Wunsch entfernt. Unabhängige Scanner, Authentifizierung, Runtime-Isolation und Git-Schutz bleiben erhalten. Keine Zugangsdaten wurden veröffentlicht.

## Runtime-Evidence

Nicht anwendbar: Connector-Produktcode und Runtime-Verhalten bleiben unverändert.

## Bekannte Einschränkungen

Das gepinnte Framework `42f34b33aeec5751ebc6829edf23996f11f3d23f` wurde für Dokumentationsprüfungen aus dem vorhandenen lokalen Objektspeicher exportiert; Framework-/MRTS-Quellen und Gitlink wurden nicht verändert. Historische Berichte und Parser-Kompatibilitätsreferenzen bleiben erhalten. Entfernte Einstellungen, Dienste und gespeicherte Zugangsdaten wurden nicht verändert.

## Verbleibende Risiken

Eine serverseitig vorgeschriebene Prüfung eines entfernten Workflows kann vor einem Merge eine getrennte Änderung der Repository-Einstellungen erfordern. Kein Merge ist autorisiert.

## Nicht ausgeführte Prüfungen mit Begründung

Vollständige Connector-Runtime-Tests und gehostete CI wurden für diese Konfigurationsentfernung nicht ausgeführt. Es wird keine Runtime- oder headgenaue gehostete Abnahme behauptet. Keine Abhängigkeiten wurden installiert.

## Finaler Diff- und Review-Status

Der abgegrenzte Diff wurde gegen die rust-Basis geprüft. Die Auslieferung beschränkt sich auf eine Aufgabenbranch mit Ziel `rust`; fremde Quellen, Framework-Gitlink und andere lokale Dateien sind ausgeschlossen.
