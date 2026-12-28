# Change Record: CR-20261228-rust-submodule-updater-route

**Sprache:** [English](CR-20261228-rust-submodule-updater-route.md) | Deutsch

Workflow-Codevorbereitung; der Liefercheckpoint steht unten. Die Abhängigkeitsintegration bleibt ein getrennter Schritt.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261228-rust-submodule-updater-route |
| Datum (UTC) | 2026-12-28 |
| Basis-Revision | `4348834dbeb4deaf400981abe203be2010ee5fdd` |

## Motivation und Problemstellung

Der Updater erlaubte Veröffentlichungen nur von Parent `master` und wählte das
offizielle Framework `refs/heads/master`. Die Migration benötigt `rust/rust`,
ohne Framework-Gitlink oder Revisionspins im abhängigen Migrations-PR zu ändern.

## Akzeptanzkriterien

Nur das bisherige Paar `master/master` oder das explizite Paar `rust/rust`
auswählen. Die vier vorhandenen Jobs und ihre Prüf-/Zugangsnachweisgrenzen
behalten. Eine vollständige Parent-SHA durch Rust-Resolver, Validator und
Publisher reichen; Änderungen der offiziellen Rust-Basis abweisen. Rust einen
frischen Lauf-/Versuchsbranch und eine eigene Draft-PR-Identität geben, ohne
alte Branchwiederverwendung oder Force-Push-Pfad. Bisherige Prüfungen für Quelle,
Abstammung, Sandbox, Inventar, Dokumente und Pins/Pfade erhalten. Das Verhalten
mit tatsächlicher Inline-Shell und lokalen Gitfixtures belegen; dauerhafte Tests
bleiben im Framework. Betriebsdokumentation in beiden Sprachen aktualisieren.

## Implementierungsentscheidung und Begründung

Der Routenschritt leitet feste Werte vom offiziellen Workflowref ab, statt freie
Branch- oder Quelleingaben anzunehmen. Rust nutzt die gestartete SHA und
`chore/update-submodules-rust-<run-id>-<run-attempt>`. Folgejobs checken die
aufgelöste SHA aus. Der Rust-Publisher prüft den offiziellen Parent-Stand vor der
App-Konfiguration und erneut nach seinem späteren Fetch; die bisherige letzte
Driftprüfung gilt weiterhin. Beide Wartungszustandsauswahlen begrenzen B/C auf
`master`. Bisherige Master-Identität und geprüfte Wiederverwendung bleiben.
Geschützte offizielle `master`-/`rust`-Validate-only-Läufe und der bisherige
exakte Reparaturref können nichts veröffentlichen. Parent-Basis-SHA und
offizieller Framework-Ref stehen im Text eines späteren Updater-PRs.

## Geänderte Dateien

- `.github/workflows/update-submodules.yml`
- `ci/README.md` und `ci/README.de.md`
- `reports/audits/change-records/CR-20261228-rust-submodule-updater-route.md` und die zugehörige `.de.md`-Fassung

Framework, MRTS, Produktquellen, Abhängigkeiten, Gitlink und Revisionspins werden nicht bearbeitet.

## Ausgeführte Befehle

Private Logs bleiben unter dem Lauf
`rust-migration-20261222/rust-dependency-updater-20261228/worker` außerhalb des
Quellcheckouts. Tests nutzen explizites `CONNECTOR_ROOT` und
`CONNECTOR_REVISION=4348834dbeb4deaf400981abe203be2010ee5fdd` mit installiertem
Python 3.15.3; lokale Gitfixtures kontaktieren keinen Publisher.

| Prüfung | Beobachtetes Ergebnis |
| --- | --- |
| Privates `route_functional_test.py` gegen den ursprünglichen Workflow | RED: 4 vorgeschlagene Rust-Routenverträge fehlgeschlagen, 1 bisherige Master-Identitätskontrolle bestanden |
| Dieselben fünf Tests gegen den ersten geänderten Workflow | GREEN: 5 bestanden in 1.822 Sekunden; tatsächliche Refauswahl, Basis-/Driftprüfungen und Abweisung der Rust-Wiederverwendung |
| Dieselben fünf Tests nach der Lauf-/Versuchskorrektur | GREEN: 5 bestanden in 1.858 Sekunden gegen finale Workflow-SHA-256 `5fa603148162d38d5718a19d470b32071dcec9ec977ac1dd9c91abc6d95ee393` |
| Installiertes `actionlint` mit ShellCheck auf `.github/workflows/update-submodules.yml` | Bestanden, Exit 0; actionlint 1.7.12 und ShellCheck 0.11.0 |
| `python -P ci/tools/new-change-record.py create --name rust-submodule-updater-route --date 2026-12-28 --base-revision 4348834dbeb4deaf400981abe203be2010ee5fdd` | Dieses Paar mit vorhandenem Generator und explizitem read-only Framework-Checkout erstellt |
| `python -P ci/tools/new-change-record.py check` | Bestanden; nur Struktur |
| `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 FRAMEWORK_ROOT="$FRAMEWORK_ROOT" PYTHON="$PYTHON" check-bilingual-docs` | Fehlgeschlagen, Exit 2: bisher fehlende deutsche Sonar-Fassung/Ziele und Links in das absichtlich uninitialisierte Framework-Submodul |
| `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 FRAMEWORK_ROOT="$FRAMEWORK_ROOT" PYTHON="$PYTHON" check-doc-links` | Fehlgeschlagen, Exit 2: bisherige Links in das absichtlich uninitialisierte Framework-Submodul |
| Unveränderte native APIs `ordinary_pair_errors` und `local_link_errors` auf den geänderten Dokumenten | Bestanden: 2 EN/DE-Paare, 4 Dateien; kein globaler Gate-PASS behauptet |
| `git diff --check` | Bestanden |
| Konfiguriertes `storage-budget check --run-root "$RUN_ROOT" --json` | Unter der bestehenden Temporary-Exceed-Registrierung bestanden; Taskdaten bleiben unter der konservativen 2-GiB-Zuteilung |

Die getrennten Framework-Funktionstests fanden, dass ein mehrzeiliger
Versuchswert `1\n2` die erste zeilenweise Lauf-/Versuchsprüfung bestand. Die
Implementierung prüft jetzt jeden vollständigen positiven Dezimalwert mit einem
eigenen Bash-Ausdruck. Dieselben sechs Framework-Tests bestanden danach in 4.118
Sekunden: tatsächliche offizielle lokale Refs, Kontext-/Validate-only-Auswahl,
gemeinsame Basis, Drift, echter Rust-A-Push in ein privates Bare-Repository und
Abweisung injizierter Rust-B/C-Zustände vor jedem Push. Diese Fixtures
veröffentlichen nichts auf GitHub. Der ursprüngliche Fehlerbeleg bleibt im
zugehörigen Framework-Auftrag erhalten.

Der ursprüngliche Resolverjob erlaubte Rust nicht; erste RED-Fehler beschreiben
den vorgeschlagenen Routenvertrag, keinen bestehenden Zulassungsbypass. Die
globalen Dokumentationsfehler bleiben erhalten; keine fremde Datei und kein
Submodul wurden für einen Pass geändert.

## Security-Auswirkung

Die Änderung betrifft Workflowrouting und Basisbehandlung. Bisherige Kontrollen
für offizielle Quelle und Kandidat bleiben aktiv; der App-Zugangsnachweis bleibt
im isolierten Publisher. Scanner, Zugangsnachweise, Schutzregeln und Quality
Gates werden nicht geändert. Im aktuellen Nutzerumfang wurde keine zusätzliche
Sicherheitsbewertung durchgeführt.

## Runtime-Evidence

Nur Workflow-Funktionsfixtures liefen. Kein Connectorhost, Kandidatennamespace,
tatsächlicher Updater-Publisher und kein Deployment liefen. Die Ergebnisse
qualifizieren keinen Connector und kein Profil und schließen die Rust-Migration
nicht ab.

## Bekannte Einschränkungen

Die von dieser Parent-Basis erfasste offizielle Framework-`rust`-Revision ist
`42f34b33aeec5751ebc6829edf23996f11f3d23f`. Ihre bisherigen Workflowverträge
erzwingen weiterhin Master-only-Routing. Nötige Vertragsänderungen werden in
einem getrennten Framework-Auftrag vorbereitet; diese Parent-Änderung ersetzt
den offiziellen Ref nicht durch einen ungemergten Featurecommit. Die tatsächliche
Abhängigkeitsintegration wartet auf eine offizielle kompatible Framework-Revision
und separat autorisierte Workflownutzung.

Globale Dokumentationsgates sind in diesem isolierten Checkout nicht grün. Die
geänderten Paare bestehen ihre nativen gezielten Prüfungen; fehlende bisherige
Sonardokumente und absichtlich nicht vorhandene Framework-Worktreeziele bleiben
unverändert.

## Verbleibende Risiken

Ein lokaler Funktionstest belegt weder einen gehosteten Lauf, konfigurierte
Publisher-App, Kandidatenkompatibilität noch aktuelle CI. Ein veränderter
offizieller Parent-/Framework-Stand oder eine belegte Rust-Wartungsidentität kann
einen späteren Lauf scheitern lassen. Eine Merge-Freigabe ist nicht enthalten.

## Nicht ausgeführte Prüfungen mit Begründung

Kein Workflowstart, GitHub-Publisher, Merge, Pinupdate, nativer Runtime-Test oder
Sicherheitsscan wurde ausgeführt. Diese Aktionen gehören nicht zur
Codevorbereitung. Getrennte Framework-Vertragslieferung und gehostete Abnahme
bleiben offen. Die ersten gehosteten Fehler sind unten erfasst. Globale
Dokumentationsfehler sind oben erfasst, statt übersprungen oder abgeschwächt zu
werden.

## Finaler Diff- und Review-Status

Die finale Workflow-SHA-256 ist
`5fa603148162d38d5718a19d470b32071dcec9ec977ac1dd9c91abc6d95ee393`.
Der Implementierungsworker hat den Fünfdateienumfang und die EN/DE-Fakten
geprüft. Ein getrennter funktionaler Review des Codecommits
`d305b3c7870a49f07ae1d3a123999d382f05cd58` ergab keine funktionalen Findings.
Er bestätigt 30 unveränderte bestehende Steps, 12 unveränderte Publisherfunktionen
und sechs unveränderte Parenthelfer. Die drei Checkoutjobs verwenden den
Resolver-SHA; der vierte Ergebnisjob hat keinen Checkout und behält seine
Kontrolllogik. Alle 25 gelesenen Dateien bleiben bis zum Readercutoff
2026-12-28T16:44:22.415434Z unverändert, verbleibende Reviewerprozesse null.
Die sechs bestehenden Routingtests sind in den 20 lokalen Git-Tests enthalten;
der Review führte sie nicht erneut aus.

## Root-Liefercheckpoint

Root hat den Codecommit normal gepusht und
[Draft-PR #628](https://github.com/Easton97-Jens/ModSecurity-conector/pull/628)
mit Basis `rust` eröffnet. Unabhängiges Rücklesen bestätigt lokale HEAD-SHA,
Remotebranch und ursprünglichen PR-Head gleich der vollständigen Code-SHA oben;
die vorbereitete Beschreibung stimmt exakt überein. Diese spätere Readeränderung
erhält die geprüfte Workflow-SHA-256 und Quellenbindung.

An dieser Code-SHA stehen die gehosteten
[Lint 52339243427](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/52339243427)
und
[Report Governance 52339243309](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/52339243309)
auf FAILURE. Die Lint-Dokumentationsausgabe bestätigt den bereits fehlenden
Begleiter `docs/sonarqube-analysis.de.md`; daraus wird keine weitere Ursache
abgeleitet. Spätere Readerhead-CI bleibt ein getrennter Beleg. Globale
Dokumentationsfehler, der ausstehende getrennte Framework-Vertrag und der
unveränderte offizielle Framework-Pin bleiben ausdrücklich erfasst. Es lief kein
Updaterstart, Merge oder Pinupdate; dieser Draft ist kein verifizierter PR und
keine Connector-/Profilabnahme.
