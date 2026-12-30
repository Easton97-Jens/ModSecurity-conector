# Connector-CI-Einstiege

**Sprache:** [English](README.md) | Deutsch

## Ownership und Aufruf

Dieses Verzeichnis enthält die CI-Helfer des Parent: das Rust-Testskript,
Versions- und Wartungswerkzeuge sowie kleine authentifizierte Einstiege in das
gepinnte Framework. Testimplementierungen, Fixtures, Inventare und
Report-Generatoren gehören zum unabhängigen Framework. Siehe
[Tests und Nachweise](../docs/testing-and-evidence.de.md).

| Pfad | Zweck |
| --- | --- |
| `tools/run-rust-tests.sh` | Prüfungen des Rust-Workspace hinter `make test-rust` und dem Workflow `test-rust` |
| `tools/spdx-headers.py` | Prüfung (`--check`) und Reparatur (`--apply`) der SPDX-Header von Parent-Quellen |
| `tools/ensure-python-env.py`, `tools/ensure-security-tools.py`, `tools/fetch_security_tool.py` | Lokale Bereitstellung der verwalteten Python-Umgebung und der gesperrten Security-Tools |
| `tools/sync-project-versions.py`, `lib/maintenance_changes.py`, `tooling/project-versions.lock.json` | Python-Versionsvertrag und die Prüfungen seines Updaters |
| `tools/update-workflow-tools.py`, `lib/workflow_action_pins.py`, `tooling/security-tools.lock.yml` | Gepinnte Workflow-Actions und Security-Tools |
| `run-trusted-framework.py` | Führt ein festes Framework-Werkzeug aus dem Framework-Gitlink einer authentifizierten Parent-Basis aus |
| `tools/sync-framework-component-versions.py`, `tools/verify-framework-candidate-contract.py`, `tools/validate-submodule-candidate-state.py`, `tools/submodule-document-projection.py`, `tools/read-framework-revisions.py`, `lib/framework_revision_pins.py` | Update-Kette des Framework-Submoduls (Workflow `update-submodules`) |
| `tools/new-change-record.py` | Legt ein EN/DE-Change-Record-Paar an |

Das Root-Makefile führt `make test-rust` selbst aus und delegiert jedes andere
Target an `$FRAMEWORK_ROOT/connector_suite/connector.mk`. Die CI ruft gepinnte
Framework-Composite-Actions oder wiederverwendbare Workflows auf. Übergeben Sie
den expliziten Connector-Checkout, die exakte Revision, den Framework-Checkout,
das Profil und eine vorhandene externe Ausgabewurzel; leiten Sie keinen
Produkt-Checkout aus dem Verzeichnis eines Skripts ab.

Bevor lokal ein delegiertes Target läuft, stellt `tools/ensure-python-env.py` den
Interpreter bereit: Es schlüsselt eine virtuelle Umgebung nach der exakten
`.python-version` und den Hashes der geprüften Locks und des Installers des
gepinnten Frameworks und befüllt sie nur über diesen Framework-Installer.
Ebenso installiert `tools/ensure-security-tools.py` die gesperrten
Release-Security-Tools zur Laufzeit in das laufprivate
`$RUNNER_TEMP/security-tools`; siehe
[CI-Security-Tooling](../docs/security/ci-security-tooling.de.md). Keiner der
beiden Helfer ist ein Test- oder Provisionierungs-Harness, und keiner läuft in
der CI. Siehe die [Variablenreferenz](../docs/reference/variables.de.md).

## Produkt- und Vertrauensgrenzen

Produktquellen, Abhängigkeiten, Build, Installation und Deployment bleiben im
Besitz des Connectors. Die Rust-Crates haben keine Laufzeitabhängigkeit vom
Framework. `ci/run-trusted-framework.py` authentifiziert die geschützte
Parent-Basis und ihren Framework-Gitlink, bevor es Framework-Code auswählt.
Kandidatenquellen sind kein vertrauenswürdiger Code. Eine fehlende
Voraussetzung ist `BLOCKED`, niemals ein automatischer Fallback oder PASS.

Der Submodul-Updater führt seinen Kandidaten-Vertragsprüfer mit isoliertem Python
(`-I`) aus. Der Vertrag `legacy-c` expandiert Parent-Workflow-Wrapper mit
Parsercode aus dem committeten Parent-Framework-Gitlink und liest Action- und
Producer-Daten aus der exakten Framework-Revision im geprüften Parent-Lock.
Diese Prüfungen sind unabhängig vom aktiven Framework-Checkout und
`FRAMEWORK_REVISION`.

Die offizielle Rust-Route wählt für den Validator und beide Publisher-Prüfungen
explizit `--product-contract rust-product-v1`. Dieser prüft den aktiven
Cargo-Workspace, das NGINX-Crate und die offizielle `ngx-rust`-Revision gegen
`Cargo.lock`. Das NGINX-Releasetupel des Kandidaten muss vor und nach der
Pin-Synchronisierung mit `ci/lib/common.sh` übereinstimmen, das als Daten aus dem
**Framework-Gitlink des committeten Parent-HEAD** gelesen wird. Ein aktualisierter
Lock oder gestagter Gitlink kann kein anderes NGINX-Tupel freigeben. Ein
NGINX-Releasewechsel benötigt seinen separaten geprüften Updateweg. Fehlende
aktive Rust-Quellen führen zum Fehler; entfernte C-Workflows werden nicht ersetzt.
Cargo-Abhängigkeitsversionen belegen keine laufende Hostversion. Kandidaten-Python
wird nicht importiert; diese Vertragsprüfung qualifiziert keine Hostlaufzeit.

Der Updater wählt einen exakten Nachfolgecommit des Frameworks. Das Framework
verantwortet seine verschachtelte MRTS-Revision; Parent trifft keine eigene
MRTS-Release- oder Abstammungsentscheidung und lädt MRTS niemals herunter. Der
vorhandene Gitlink-Leser leitet `mrts_sha` aus genau diesem Framework-Commit ab
und übergibt den Wert explizit an Vertragsprüfer und Synchronisierung, damit der
Revisions-Lock konsistent bleibt. Allowlist-Prüfungen für verschachtelte Topologie
und URLs bleiben aktiv; ein initialisierter MRTS-Checkout ist nicht erforderlich.

## Offizielle Updater-Routen

[Update submodules](../.github/workflows/update-submodules.yml) wird vom
offiziellen Parent-Branch gestartet und wählt ein festes Repositorypaar. Es gibt
keine freie Eingabe für Branch oder Quell-URL.

| Parent-Branch | Offizieller Framework-Ref | Wartungsbranch |
| --- | --- | --- |
| `master` | `refs/heads/master` | `chore/update-submodules` mit der bisherigen geprüften Behandlung der Wartungszustände |
| `rust` | `refs/heads/rust` | `chore/update-submodules-rust-<run-id>-<run-attempt>`, für jeden Lauf/Versuch neu erstellt |

Die Rust-Route erfasst die vollständige Parent-SHA des gestarteten Laufs einmal.
Validator und Publisher checken genau diese Revision aus, statt einen späteren
Defaultbranch-Stand zu verwenden. Der Publisher prüft den offiziellen
Parent-`rust`-Stand vor dem Bezug seines App-Zugangsnachweises und erneut während
der Veröffentlichungsvorbereitung. Eine veränderte Basis lässt den Lauf
fehlschlagen. Auflösung des offiziellen Framework-Refs, Abstammungsprüfungen,
Kandidatenzustandsprüfung, read-only Sandbox und Prüfungen registrierter
Komponentendaten, Pins, Dateimodi und Pfade bleiben erforderlich.

Die Rust-Veröffentlichung akzeptiert nur einen fehlenden Wartungsbranch und
keinen passenden offenen PR. Ein vorhandener Branch oder PR lässt sie
fehlschlagen; Rust kann die bisherigen Master-Pfade für Aktualisierung oder
Wiederverwendung und deren Lease-gebundene Pushes nicht betreten. Eine spätere
erfolgreiche Veröffentlichung erstellt einen separaten Draft PR mit Ziel `rust`,
eigenem Titel und Marker. Automatisches Mergen ist nicht aktiviert.

`validate_only` veröffentlicht weiterhin nichts. Es akzeptiert geschützte
offizielle `master`- oder `rust`-Refs und den bisherigen exakten Reparaturref
`fix/ci-enforce-readonly-submodule-validation`; der Reparaturpfad behält die
Master-Frameworkquelle. Sein Publisher wird übersprungen.

Workflow-Vertragstests gehören dem Framework und werden separat geliefert.
Die ausgewählte offizielle Framework-Revision muss vor einer Veröffentlichung
die aktuellen Kandidatenverträge erfüllen. Ein Featurebranch-Commit ersetzt
niemals den offiziellen Framework-Ref. Das Vorbereiten dieser Route aktualisiert
weder Gitlink noch Revisionspin, startet keinen Updater und erteilt keine
Merge-Freigabe.

## Rust-CI und Analyse

`test-rust.yml` behält die Stable-/MSRV-Prüfungen des Workspace und striktes
Clippy. `test-rust-framework-contract.yml` prüft auf `rust`-Pull-Requests und
-Pushes getrennt die Rust-API, authentifizierten Produktquellen und Common-
Katalogauswahl des exakt aufgezeichneten Framework-Gitlinks. Es verlangt einen
aufgezeichneten Standardverbund, führt null Fälle aus und ändert keine
Revisions-Pins. Die geerbte Abhängigkeit
`42f34b33aeec5751ebc6829edf23996f11f3d23f` stellt die nötige Rust-API noch nicht
bereit; sie muss über den dedizierten Submodul-Update-Prozess eintreffen.

`sonarqube.yml` besitzt die Rust-Sonar-Integration mit Scope in der Root-Datei
`sonar-project.properties`. Nötige Prüfungen stehen inline im Workflow-YAML.
Nur der gepinnte offizielle Scan-Schritt erhält den Token und wartet auf das
abschließende Quality Gate. Er erzeugt keinen Coverage- oder Clippy-Bericht;
der entfernte eigenständige Sonar-Coverage-CLI ist kein unterstützter Einstieg.
Ein lokaler Sonar-Scan ist keine Voraussetzung für Repository-Lesezugriffe.
Die bestehenden OSV-, Gitleaks- und Actions-/Rust-CodeQL-PR-Prüfungen wählen
auch `rust`. Siehe [CI-Security-Tooling](../docs/security/ci-security-tooling.de.md)
für Scope, Vertrauensgrenzen und noch ungeprüfte Voraussetzungen gehosteter
Analyse.

## Evidence

Eine statische Prüfung, ein Build, ein Workflowerfolg oder ein
Konfigurationsladen belegt nur die eigene Ebene. Framework-Rust-Quell-/
Katalogzulassung und dessen ausdrücklich ausgewählter Common-Probe bleiben
von Parent-Workspace-Prüfungen und nativen Hostnachweisen getrennt. Der neue
Workflow für den aufgezeichneten Vertrag schreibt Quell-/Katalognachweise
mit null ausgeführten Fällen. Entwicklungsverbünde qualifizieren kein
aufgezeichnetes Standardpaar. Laufartefakte bleiben außerhalb beider
Quellcheckouts.

## Pflege

Testimplementierung und reine Testabhängigkeiten werden im Framework ergänzt.
Hier bleiben nur kleine gepinnte Integrationsaufrufe. Bei Vertragsänderungen
werden beide Sprachfassungen und der Change Record des Repositorys
aktualisiert. Framework und Connector haben getrennte Branches, Commits und PRs;
zuerst wird das Framework integriert, danach der Connector-Gitlink und die
Full-SHA-CI-Referenzen. Ein Testlauf impliziert keinen Merge.
