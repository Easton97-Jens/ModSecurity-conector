# Change Record: CR-20261214-pr-workflow-concurrency

**Sprache:** [English](CR-20261214-pr-workflow-concurrency.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-pr-workflow-concurrency |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation und Problemstellung

Fünf Workflows starteten sowohl bei uneingeschränktem Push als auch bei einer Pull-Request-Aktualisierung. Bei aufeinanderfolgenden PR-Ständen konnten ältere Läufe weiter Kapazität belegen.

## Akzeptanzkriterien

Eine normale Aktualisierung eines PR-Branches löst einen Workflow nur über das Pull-Request-Ereignis aus. Ein neuer Lauf ersetzt ältere Läufe desselben Workflows und PRs. Andere PRs, master, manuelle und zeitgesteuerte Läufe werden durch diese Regel nicht abgebrochen.

## Implementierungsentscheidung und Begründung

Die fünf uneingeschränkten Push-Auslöser gelten nur noch für master. Alle 23 normalen PR-Workflows werden nach Workflow und PR-Nummer gruppiert; andere Ereignisse nutzen eindeutige Lauf-ID und Versuchsnummer. Geschützte Dispatch-Workflows und alle Steuerungen auf Job-Ebene bleiben unverändert.

## Geänderte Dateien

- `.github/workflows/ci-findings-regressions.yml`
- `.github/workflows/ci-security-codeql.yml`
- `.github/workflows/ci-security-osv.yml`
- `.github/workflows/ci-security-scorecard.yml`
- `.github/workflows/ci-security-secrets.yml`
- `.github/workflows/ci-security-workflow-lint.yml`
- `.github/workflows/common-runtime-concurrency.yml`
- `.github/workflows/lint.yml`
- `.github/workflows/protocol-contract.yml`
- `.github/workflows/quick-framework-check.yml`
- `.github/workflows/sonar-native-security.yml`
- `.github/workflows/sonarqube.yml`
- `.github/workflows/test-apache.yml`
- `.github/workflows/test-common.yml`
- `.github/workflows/test-connectors-with-crs-no-mrts.yml`
- `.github/workflows/test-envoy.yml`
- `.github/workflows/test-haproxy.yml`
- `.github/workflows/test-lighttpd.yml`
- `.github/workflows/test-nginx-exact-head.yml`
- `.github/workflows/test-nginx.yml`
- `.github/workflows/test-traefik.yml`
- `.github/workflows/validate-go-candidate.yml`
- `.github/workflows/verified-report-governance.yml`
- Dieser Change Record und seine englische Fassung

## Ausgeführte Befehle

- Prüfsummenvalidiertes actionlint 1.7.12: `actionlint -color=false -shellcheck='' -pyflakes='' <23 betroffene Workflow-Dateien>`: Exit 0.
- Python-/PyYAML-Vergleich mit dem Basisstand: Alle 23 geänderten Workflows ließen sich parsen. Nur Concurrency auf oberster Ebene und fünf Push-Filter unterscheiden sich. Workflow-Dateien ohne PR-Auslöser sind bytegleich.
- Gepinntes Framework-Skript `check-github-actions-workflows.py --workflow-root <Workflow-Verzeichnis>`: Basis und Kandidat ergaben dieselben 122 normalisierten Meldungen; keine neue Meldung.

## Security-Auswirkung

Berechtigungen, Action-Pins, Checkout-Einstellungen, Schritte, Identitäten erforderlicher Jobs und geschützte Workflow-Definitionen bleiben unverändert.

## Runtime-Evidence

Keine Laufzeitnachweise gesammelt oder beansprucht. Die Änderung betrifft nur die GitHub-Actions-Planung.

## Bekannte Einschränkungen

Concurrency behält den neuesten Lauf pro Workflow und PR, nicht einen einzigen Workflow für den ganzen PR. GitHub garantiert keine Reihenfolge innerhalb einer Concurrency-Gruppe.

## Verbleibende Risiken

Gehostete Läufe müssen das neue Scheduling bestätigen. Meldungen des Basisstands werden hier nicht behoben.

## Nicht ausgeführte Prüfungen mit Begründung

Kein echter Test-Push zur Beobachtung des Abbruchs. ShellCheck und Pyflakes waren beim gezielten YAML-/Ausdrucks-Lint deaktiviert; ausführbare Schritte bleiben unverändert.

## Finaler Diff- und Review-Status

Statische Prüfungen abgeschlossen. Gehostete Validierung und menschlicher Review stehen aus.
