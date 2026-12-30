# Change Record: CR-20261230-rust-updater-product-contract

**Sprache:** [English](CR-20261230-rust-updater-product-contract.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261230-rust-updater-product-contract |
| Datum (UTC) | 2026-12-30 |
| Basis-Revision | `adf2e28fcb74a407b0476d755607bcc68802e50f` |

Dies ist der Parent-Implementierungsrecord. Framework-Tests und deren generierte
Metadaten haben eine getrennte Änderungs- und Auslieferungsgrenze. Dieser lokale
Snapshot behauptet kein Ergebnis gehosteter CI und keinen Merge.

## Motivation und Problemstellung

Updater-Lauf `52697203689` wendete den Legacy-Kandidatenvertrag auf das
Rust-Produkt an und verlangte retirierte C-NGINX-Workflows. Der Validator
benötigt eine explizite Produktauswahl bei unverändertem Standard für
Legacy-Aufrufer. Der Workflow muss dieselbe Produktauswahl durch Validierung
und Veröffentlichung reichen, einschließlich der Prüfung vor und nach der
Synchronisierung der Komponenten.

## Akzeptanzkriterien

Die Standardroute `legacy-c` und ihre bisherigen Prüfungen bleiben erhalten.
Explizites `rust-product-v1` prüft den aktuellen Cargo-Workspace, das
NGINX-Modulmanifest sowie die offiziellen `ngx-rust`-Dependency-/Lock-Bindungen.
Unbekannte Produktverträge werden zurückgewiesen. Das NGINX-Tupel des Kandidaten
muss der unveränderlichen Basis aus dem Framework-Gitlink des committed
Parent-`HEAD` entsprechen; Kandidat und aktualisierter Lock definieren sie nicht.
Bestehende Framework-/MRTS-Identitätsprüfungen liegen weiterhin vor der
Produktverzweigung. Produktbegleiterpfade und ausgewählte Releaseidentitäten
bleiben unverändert.

Die eingegrenzten Rust- und Legacy-Tests, Updater-Assertions, Metadatenprüfungen
und getrennten Dokumentationsprüfungen müssen mit ihrem tatsächlichen Status
berichtet werden.

## Implementierungsentscheidung und Begründung

`verify_contract` erhält ein ausschließlich benanntes Produktargument mit
`legacy-c` als Standard; die CLI bietet dieselben zwei Auswahlwerte.
Der Rust-Zweig prüft `Cargo.toml`, `modsecurity-connectors/nginx/Cargo.toml`
und `Cargo.lock`, darunter die direkte vendored-Dependency `ngx` sowie den
offiziellen Patch von `https://github.com/nginx/ngx-rust` mit vollständiger
Revision und passender Lock-Identität.

Die Rust-NGINX-Übergabe liest begrenzte Common-Daten aus dem unveränderlichen
Framework-Blob, den der Gitlink des committed Parent-`HEAD` auswählt.
Kandidatengesteuerte Common-Daten und ein nach der Synchronisierung
aktualisierter Lock können diese Basis nicht neu definieren. Der bestehende
Legacy-Prüftail, 36 weitere vorhandene Definitionen und die herausgelösten
Parserguards sind laut geliefertem Erhaltungsbeleg bytegleich. Kein
NGINX-Release wird geändert.

Der Resolver liefert einen expliziten Produktvertragsoutput für Validierung
und Veröffentlichung; alle drei Kandidatenvalidator-Aufrufe führen den
gewählten Vertrag mit. Die sechs erlaubten Produktionsbegleiter bleiben
unverändert. Das CI-README-Paar erläutert diese API, die unveränderliche Basis,
den Unterschied zwischen Cargo- und Host-NGINX-Versionen sowie die retirierte
Erwartung an das Sealing von C-Dokumentation.

## Geänderte Dateien

- `.github/workflows/update-submodules.yml`: explizites Produktvertragsrouting.
- `ci/tools/verify-framework-candidate-contract.py`: Legacy-/Rust-API und Validierung gegen die committed Basis.
- `ci/README.md` und `ci/README.de.md`: gepflegte Befehls- und Vertragsbeschreibung.
- Dieses Parent-Change-Record-Paar auf Englisch und Deutsch, mit dem nativen Scaffold angelegt.

Framework-eigene Testerweiterungen, Inventare, Archiv und Framework-Record
liegen außerhalb des Parent-Commits. Diese Änderung aktualisiert keinen
Quellrevisionspin, Framework-/MRTS-Gitlink, keine Requirements und keinen
Dependency-Lock.

## Ausgeführte Befehle

Die folgenden Ergebnisse wurden von den jeweiligen Ausführungsownern geliefert;
dieser Dokumentationsworker wiederholte deren Funktionstests oder CLI-Probe
nicht. Die Evidenz gehört zum privaten Lauf
`merge-rust-prs-20261230/candidate-contract`.

| Befehl oder Prüfung | Beobachtetes Ergebnis | Evidenzgrenze |
| --- | --- | --- |
| Natives `ci/tools/new-change-record.py create` mit Name `rust-updater-product-contract`, Datum `2026-12-30` und obiger Basisrevision | Exit 0; beide Parent-Records angelegt. | Ausschließlich Dokumentationsscaffold. |
| Ein neuer positiver Rust-Test vor der Implementierung | RED erhalten: seine zwei Subtests endeten um `06:58:11` mit `TypeError`; ursprüngliche Quellhashes vor/nach unverändert. Die übrigen fünf Rust-Methoden entstanden danach vor GREEN. | Vom Integrator gelieferte TDD-Evidenz. |
| Sechs Rust- und zehn vorhandene Legacy-Git-Kontexttests | Testowner meldet alle 16 PASS. | Eingegrenzte Validator-Vertragstests. |
| Drei statische Updater-Tests, erste Wiederholung | Zwei PASS; ein struktureller Digest-Drift nach den expliziten Produktargumenten. Der ursprüngliche Fehler bleibt erhalten. | Früheres Ergebnis, getrennt von der finalen Wiederholung. |
| Drei statische Updater-Tests, finale Wiederholung | Alle drei PASS nach der geprüften Freigabeaktualisierung für die exakten Quellen. | Eingefrorener Testbeleg; keine Tests übersprungen oder gemockt. |
| Tatsächliche explizite Rust-Kandidaten-CLI gegen die obige Parent-Basis und Framework `78b315011089482e9e2f1d2b6062bb5989876d4d` | Exit 0 in `0.582` Sekunden; `status=verified`, `nginx_release_tag=release-1.31.11`. | `root-cli-probe.json` enthält die wörtliche vollständige argv des tatsächlichen Aufrufs. |
| Root-Workflow-Actionlint und ShellCheck | PASS für die eingegrenzte Workflowänderung gemeldet. | Nur Workflow-Syntax-/statische Prüfungen. |
| Vollständiges Validator-Ruff vor und nach der Änderung | FAIL mit denselben sieben Diagnosen in beiden Snapshots; keine neuen Diagnosen. | Kein vollständiges Ruff-PASS behauptet. |

Die tatsächliche CLI verwendete den erwarteten committed Parent-Framework-SHA
`42f34b33aeec5751ebc6829edf23996f11f3d23f` und die unveränderte
MRTS-Identität des Kandidaten. Der SHA-256 des gelieferten Belegs lautet
`8395ebb8edd32816199b208fa141740a93ec5860cce07821162988d57fe6e66a`.
Der eingefrorene Validator hat SHA-256
`b0af598ea5008fac3d30eac9789fa31f8c5f14313a2c47b81cd801e01b839b3f`;
der Workflow hat SHA-256
`18456a481195cfe850aa4daf4c75fb68e65db75bdf950d0e16f480db2fa16da2`.
Der gelieferte Validator-Erhaltungsbeleg hat SHA-256
`105eea49ecb60050bcd8ca959384bca112d943d22c9c6b3d01e4e1f311d9deb0`.

## Security-Auswirkung

Dies ist eine Kompatibilitätskorrektur des Produktvertrags. Bestehende
Identitäts-, Parser- und Ablehnungsprüfungen bleiben wirksam; es wird keine
Connector-Sicherheitsbewertung behauptet.

## Runtime-Evidence

Für diese Updater-Vertragsänderung wurde kein Connector-Host-, Native-Transaktions-,
Protokoll- oder Lifecycle-Lauf ausgeführt. Die CLI-Quellvalidierung qualifiziert
weder NGINX-Runtimeverhalten noch ein neues Release.

## Bekannte Einschränkungen

Die final gelieferten Ergebnisse sind 16 Kontexttests und drei statische
Updater-Tests PASS, außerdem Ruff- und AST-Prüfungen beider Dateien PASS. Der
separate vollständige Validator-Ruff-Aufruf bleibt FAIL mit sieben unveränderten
bestehenden Diagnosen. Gehostete Prüfungen und normale Integration sind separat
zu bestätigen.

## Verbleibende Risiken

Parent- und Framework-Änderungen benötigen getrennte Prüfung und Auslieferung.
Ein lokal verifizierter Kandidatenbeleg weist nur den gewählten Quellvertrag nach;
er belegt weder Veröffentlichung durch den gehosteten Updater noch
Connector-Abnahme. Spätere Quelländerungen erfordern eine neue Prüfung der
exakten Quellen.

## Nicht ausgeführte Prüfungen mit Begründung

Dieser Dokumentationsworker führt keine Unit-, Native-/Host-/C++-Suiten,
Installation, Netzoperation oder Scanner aus. Parent-Root-Make wurde nicht
aufgerufen, weil dessen automatische Umgebungs-/Toolbereitstellung für die
Record-Wartung unnötig ist. Finale native Parent-Record-Validierung und
Framework-Dokumentationsergebnisse werden nach dem jeweiligen Quell-/Dokumentfreeze
separat erfasst.

## Finaler Diff- und Review-Status

Das Parent-Record-Paar wurde mit dem nativen Autor erzeugt und mit den obigen
beobachteten sowie explizit zugeordneten Fakten gefüllt. Der eingefrorene Testbeleg hat SHA-256
`eedaebd2abfd71eca6b34d675dc75394981790eabc1d3950643a7410b03ccb4b`.
Seine finalen Ergebnisse ersetzen den früheren laufenden Status; der ursprüngliche
Fehler bleibt davon getrennt. Finale Metadaten-/Dokumentationsprüfungen und Hashes
gehören zum separaten Auslieferungsbeleg. Git-Diff-Review, Commit, Push und Merge
übernimmt der Integrator. Dieser Snapshot behauptet keine dieser
Auslieferungsaktionen.
