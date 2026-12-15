# Build-Dokumentation

**Sprache:** [English](README.md) | Deutsch

Dieser Bereich erläutert, wie Root- und Connector-Make-Targets ausgewählte
Connector-Routen vorbereiten und bauen. Ein Build-, Link- oder Config-Load-
Ergebnis ist keine Runtime-Evidence und erhebt keinen Production-, CRS-,
HTTP/2-, HTTP/3-, vollständige-Matrix- oder Strict-für-alle-Connectoren-Claim.

## Build-Eingaben und sichere Pfade

Das Root-Makefile leitet seinen Arbeitsbaum unter
<code>VERIFIED_RUN_ROOT</code> ab. Setzen Sie für einen reproduzierbaren
lokalen Build <code>BUILD_ROOT</code> auf ein absolutes, beschreibbares
Verzeichnis außerhalb des Checkouts:

~~~sh
make build-nginx BUILD_ROOT="/srv/modsecurity-work/build"
~~~

<code>BUILD_ROOT</code> ist optional, weil das Makefile
<code>VERIFIED_RUN_ROOT/build</code> ableitet, wenn kein Wert bereitgestellt
wird. Der Beispielwert <code>/srv/modsecurity-work/build</code> ist ein
absoluter Runtime-Pfad, kein Repository-Default. Verwenden Sie weder
Repository-Root noch Systemverzeichnis oder einen Pfad mit Secrets. Details zu
Format, Scope, Auswirkung und Sicherheit stehen unter
[Konfigurationsvariablen](../reference/variables.de.md#runtime-und-repository-pfade).

Der Platzhalter <code>&lt;connector&gt;</code> bedeutet genau einen von
<code>apache</code>, <code>nginx</code>, <code>haproxy</code>,
<code>envoy</code>, <code>traefik</code> oder <code>lighttpd</code>.
Verwenden Sie zum Beispiel <code>make build-nginx</code>; schreiben Sie nicht
literally <code>make build-&lt;connector&gt;</code>.

## Target-Familien

| Target | Zweck | Voraussetzungen / wichtige Variablen | Erzeugte Ausgabe | Grenze |
|---|---|---|---|---|
| <code>make check-framework</code> | Prüft, dass das Framework verfügbar ist | <code>FRAMEWORK_ROOT</code> zeigt auf einen vorhandenen Framework-Checkout | Konsolenergebnis | Baut keinen Connector |
| <code>make setup-dev</code> | Installiert oder bereitet Entwicklungs-Python-Dependencies über das Framework vor | <code>PYTHON</code>, <code>FRAMEWORK_ROOT</code> | Änderungen der Entwicklungsumgebung außerhalb versionierter Sources | Bereitet nicht jede Host-Komponente vor |
| <code>make prepare-runtime-components</code> | Holt/baut wiederverwendbare gepinnte Host-Komponenten | Sichere Build-/Cache-Pfade, optionale Source-Pin-Variablen | Component-Cache und Environment-Snapshot | Führt keinen Connector-Lifecycle-Traffic aus |
| <code>make build-<connector></code> | Führt die ausgewählte Connector-Build-Stage aus | Framework, Build-Root, target-spezifische Host-Eingaben | Connector-spezifische Build-Ausgabe | Erfolgreicher Build ist kein Config- oder Runtime-Nachweis |
| <code>make build-all-connectors</code> | Führt die Build-Stage für alle sechs Connector-Namen aus | Alle relevanten Host-/Component-Voraussetzungen | Per-Connector-Build-Ausgabe | Aggregate-Build erzeugt keine Full-Lifecycle-Evidence |
| <code>make check-config-<connector></code> | Lädt/prüft die ausgewählte Connector-Konfiguration | Vorbereiteter ausgewählter Build und Konfiguration | Config-Load-Diagnostik | Sendet keinen Traffic |
| <code>make prepare-open-connector-runtimes</code> | Bereitet ausgewählte Envoy-, Traefik- und lighttpd-Host-Eingaben vor | Framework- und Cache-/Provisionierungs-Voraussetzungen | Component-Preparation-Ausgabe | Vorbereitung ist keine Capability-Promotion |
| <code>make lint</code> | Führt Source-, Contract- und dokumentationsorientierte Checks aus | Python, Shell-Tools, Framework, C-Toolchain, wo vorhanden | Diagnostik | Kein All-Host-Runtime-Test |

Prozess-Exit-Code <code>0</code> bedeutet nur, dass das aufgerufene Target
seinen technischen Vertrag erfüllte. <code>1</code> ist ein allgemeiner
Fehler, <code>2</code> ungültige Eingabe/Contract-Validierung und
<code>77</code> eine fehlende optionale oder erforderliche
Umgebungsvoraussetzung. Das Statusvokabular steht unter
[Testing](../testing-and-evidence.de.md).

## Parent-CI-Python-Versionsvertrag

Dieser eingecheckte Parent-GitHub-Actions-Vertrag hält die implementierte
Interpreterstrategie, Workflow-Grenzen und lokale statische
Validierungsevidenz fest. Er stellt keine GitHub-Actions-Ausführung, keinen
Remote-CI-Lauf, Pull Request, Review oder Delivery-Erfolg dar.

### Kanonischer Interpreter und Strategie

Die eingecheckte Root-[`.python-version`](../../.python-version) ist die generierte
Setup-Action-Ansicht von `python_version` aus der kanonischen
[`ci/tooling/project-versions.lock.json`](../../ci/tooling/project-versions.lock.json).
Ihr erforderlicher Inhalt ist das exakte stabile Release <code>3.15.2</code>. Jeder normale Python-ausführende Job aus
der folgenden Inventarisierung muss vor seiner ersten direkten oder indirekten
Python-Nutzung `actions/setup-python` ausführen mit:

~~~yaml
python-version-file: .python-version
check-latest: false
~~~

Das Versionsliteral darf nicht in Workflow-YAML dupliziert werden. Die
Setup-Action wird separat Action-gepinnt; ein Action-Lock-Record ist keine
Interpreterversionsquelle. Die akzeptierte Setup-Referenz ist der bereits
vorhandene unveränderliche Pin
`actions/setup-python@6d4fd22b20465ccc0f7354476588e8df7c9ca0e0 # v7.1.0`,
der auch in `ci/tooling/security-tools.lock.yml` dokumentiert ist; der
Contract-Checker muss diese v7-Referenz statt einer veralteten v6-Erwartung
validieren. Nach dem Setup muss der Workflow-Vertrag validieren, dass `python`
und `python3` äquivalente konfigurierte Python-<code>3.15.2</code>-Interpreter
auswählen, bevor einer der Namen, ein
Python-gestütztes Make-Target oder eine indirekte Framework-Prüfung verwendet
wird. Kein normaler Job darf auf einen ambienten Runner-, Bootstrap-,
Virtual-Environment- oder System-`python3`-Interpreter zurückfallen.

| Alternative | Entscheidung | Begründung |
| --- | --- | --- |
| Floating `3.15` | Abgelehnt | Eine spätere Runner-/Tool-Cache-Auflösung kann stillschweigend ein anderes Patch-Release auswählen und Patch Drift erzeugen. |
| Exaktes `3.15.2` aus einer eingecheckten `.python-version` | Ausgewählt | Der exakte stabile Patch ist reviewbar und reproduzierbar, während `python-version-file` allen abgedeckten Jobs dieselbe Quelle gibt. |
| Exakte Version plus permanenter Canary-Workflow | Abgelehnt | Die unabhängige schreibgeschützte Candidate-Validierungs-Stage unten validiert einen vorgeschlagenen Patch vor der Veröffentlichung; ein zusätzlicher Canary würde diese Kontrolle duplizieren, ohne die Publisher-Trust-Grenze zu ändern. |

Für Python 3.15 werden die Parent-CI-Abhängigkeiten aus einem aufgabeneigenen
Virtual Environment mit `python ci/tools/install-ci-dependencies.py --build-root "$RUNNER_TEMP"`
installiert; `RUNNER_TEMP` wählt dabei ein zugelassenes externes Verzeichnis.
Die geprüfte `requirements-ci.lock` pinnt die offizielle PyYAML-`6.0.3`-Quelle;
die eigene `requirements-ci-build.lock` pinnt die Builder-Wheels. Dies ist die
einzige Sourcebuild-Ausnahme, solange offizielle CPython-3.15-Wheels fehlen.
Der Helper prüft Wheel-Metadaten und Hashes vor der Installation in den gewählten
Interpreter; der [vollständige Abhängigkeitsbuild-Vertrag](../security/ci-security-tooling.de.md#geprüfter-ci-abhängigkeitsbuild-für-python-315)
beschreibt Zielschutz, Candidate-Versionen, Framework-Versionsabgleich und die
Grenze des Netzwerknachweises. Hosted-CI verwendet den ausdrücklich geschützten
Modus `--ci-toolcache`; sie ersetzt den Setup-Interpreter nicht und ändert `GITHUB_PATH` nicht.

### Aktuelle Parent-Workflow-/Job-Inventarisierung

Das geschlossene Inventar im [Python-Workflow-Checker](../../modules/ModSecurity-test-Framework/connector_suite/modsecurity_connector_ci/checks/common/check-python-version-contract.py)
enthält 41 normale Jobs, einen Candidate-Job, zwei unveränderlich gepinnte
Protected-Aufrufe, einen lokalen wiederverwendbaren Aufrufer und einen geprüften
System-Python-Namespace-Job. Normale Jobs wählen `.python-version` und prüfen den
exakten Setup-Interpreter vor der Python-Nutzung. Nicht gelistete Jobs,
dynamische Executable-Köpfe, veränderliche Action-Referenzen und Selector-Drift
lassen den Vertrag fehlschlagen.

| Workflow | Jobs | Interpreter-Vertrag |
| --- | --- | --- |
| `ci-findings-regressions.yml` | `nginx-b09-regression` | Kanonisches Python `3.15.2` |
| `ci-security-codeql.yml` | `trusted-go-version` | Kanonisches Python `3.15.2` |
| `ci-security-secrets.yml` | `advisory-full-history`, `pull-request-range` | Kanonisches Python `3.15.2` |
| `ci-security-workflow-lint.yml` | `actionlint`, `apr-util-provenance`, `zizmor` | Kanonisches Python `3.15.2` |
| `lint.yml` | `scaffold-lint` | Kanonisches Python `3.15.2` |
| `nginx-root-broker.yml` | `trusted-root-smoke` | Kanonisches Python `3.15.2` |
| `open-connectors-smoke.yml` | `open-connectors-smoke` | Kanonisches Python `3.15.2` |
| `protocol-contract.yml` | `nginx-profile-and-client-preflight`, `protocol-contract` | Kanonisches Python `3.15.2` |
| `quick-framework-check.yml` | `quick-check` | Kanonisches Python `3.15.2` |
| `reusable-five-connectors-profile.yml` | `aggregate`, `no-crs`, `resolve-profile` | Kanonisches Python `3.15.2` |
| `run-protected-nginx-root-broker.yml` | `prepare-manifests`, `verify-evidence` | Kanonisches Python `3.15.2` |
| `test-apache.yml` | `apache-autotools-bootstrap`, `apache-structure` | Kanonisches Python `3.15.2` |
| `test-common.yml` | `common-structure` | Kanonisches Python `3.15.2` |
| `test-connectors-with-crs-no-mrts.yml` | `aggregate-with-crs-no-mrts`, `connector-mode` | Kanonisches Python `3.15.2` |
| `test-envoy.yml` | `envoy-contract` | Kanonisches Python `3.15.2` |
| `test-full-smoke-sequential.yml` | `manual-heavy-runtime-validation` | Kanonisches Python `3.15.2` |
| `test-haproxy.yml` | `haproxy-structure` | Kanonisches Python `3.15.2` |
| `test-lighttpd.yml` | `lighttpd-contract` | Kanonisches Python `3.15.2` |
| `test-nginx-exact-head.yml` | `nginx-exact-head` | Kanonisches Python `3.15.2` |
| `test-nginx.yml` | `nginx-structure` | Kanonisches Python `3.15.2` |
| `test-traefik.yml` | `traefik-contract` | Kanonisches Python `3.15.2` |
| `update-go-version.yml` | `create-go-update-pr`, `resolve-go-release`, `validate-go-release` | Kanonisches Python `3.15.2` |
| `update-python-version.yml` | `publish-python-update`, `resolve-python-patch` | Kanonisches Python `3.15.2` |
| `update-submodules.yml` | `create-submodule-update-pr`, `validate-submodule-update` | Kanonisches Python `3.15.2` |
| `update-workflow-tools.yml` | `publisher`, `resolver`, `validator` | Kanonisches Python `3.15.2` |
| `verified-report-governance.yml` | `report-governance` | Kanonisches Python `3.15.2` |
| `update-python-version.yml` | `validate-python-patch` | Unabhängig aufgelöster exakter stabiler `3.15.N`-Candidate; kein Downgrade |
| `run-protected-nginx-root-broker.yml` | `run-no-crs-broker`, `run-with-crs-broker` | Vorhandenes unveränderlich gepinntes Protected-Reusable-Workflow-Tupel |
| `all-connectors-no-crs.yml` | `no-crs` | Exakter lokaler Aufrufer `$/.github/workflows/reusable-five-connectors-profile.yml`; sein festes `./`-Äquivalent wird ebenfalls akzeptiert |
| `run-trusted-lighttpd-namespace-dispatch.yml` | `trusted-lighttpd-namespace` | Geprüftes festes `/usr/bin/python3` im bereinigten, unprivilegierten AppArmor-Namespace |

Die Namespace-Ausnahme verlangt sowohl den literalen geprüften Digest des gesamten
Workflows als auch den vollständigen eigenen Trust-Validator. Setup/Checkout vor
seinem privilegierten Bootstrap würde seine Trust-Grenze überschreiten. Dies ist
keine Python-3.15-Qualifizierung; jede Änderung erfordert einen neuen Profilreview.
Beide Sprach-Checker lesen reguläre Action-Pins aus der zentralen Security-Tool-Lockdatei.
SHA und Provenienzkommentar bleiben so auch bei einem vom eingeschränkten Updater
vorgeschlagenen Release abgestimmt.

### Vertrag für den sicheren Stable-Patch-Updater

Der Updater behält seine eigene Candidate-Grenze. Der eingecheckte Workflow
`.github/workflows/update-python-version.yml` hat genau vier Jobs:

| Job | Interpreter und Trust-Grenze | Erforderliches Verhalten |
| --- | --- | --- |
| `resolve-python-patch` | Exakter vertrauenswürdiger Event-SHA und aktuelle kanonische `.python-version`; `contents: read` | Ruft die feste offizielle strukturierte Python-Release-API `https://www.python.org/api/v2/downloads/release/?is_published=true` über HTTPS mit exaktem Host `www.python.org`, ohne Redirects, mit `application/json`, begrenzter Response-Verarbeitung und Schema-Validierung auf. Seine getestete Schnittstelle `--check --json` gibt `status`, `current_version`, `latest_version` und `update_available` aus; sie schlägt nur einen höheren stabilen `3.15.N`-Patch vor. |
| `validate-python-patch` | Exakter vertrauenswürdiger Event-SHA und unabhängig installierter Candidate; `contents: read` | Löst den Candidate mit `--expected-version` erneut auf, prüft den exakten Candidate-Interpreter, installiert hash-gesperrte CI-Abhängigkeiten, führt `pip check`, Compile/Contracts/fokussierte Tests und `make check-ci-security-contract` aus; keine Source- oder Branch-Mutation. |
| `publish-python-update` | Kanonisches Nicht-Fork-Event auf `master`, aktuelles vertrauenswürdiges `origin/master`; normales `GITHUB_TOKEN` hat `contents: read` | Der einzige App-Secret-Consumer erstellt das vorhandene gepinnte GitHub-App-Token mit nur `Contents: write` und `Pull requests: write`, baut den Wartungs-Branch von aktuellem master neu auf und darf nur den passenden Same-Repository-Draft-PR erstellen oder aktualisieren. |
| `report-python-update-outcome` | Läuft immer; `permissions: {}` | Schlägt bei inkonsistenten Resolver-/Validator-/Publisher-Resultaten fehl und schreibt für das aktuelle oder unabhängig validierte/veröffentlichte Resultat eine englische/deutsche Zusammenfassung. |

Die einzigen Trigger sind der geplante Montagslauf und ein manueller
`workflow_dispatch`; es gibt keinen Push- oder Pull-Request-Trigger. Die
Concurrency-Gruppe lautet
`modsecurity-conector-python-version-maintenance-${{ github.repository }}`
mit `cancel-in-progress: false`. Resolver, Validator und Publisher verlangen
jeweils das exakte kanonische Repository, ein Nicht-Fork-Event, den literalen
Default-Branch/Ref `master` sowie ein Zeitplan- oder manuelles Event, bevor sie
`${{ github.sha }}` mit dem gepinnten Framework-Submodule und ohne persistierte Credentials auschecken.

Vor der Ausgabe von Resolver-Job-Outputs lädt der Workflow den festen
Helper `ci/tools/python_runner_builds.py` aus dem gepinnten Framework-Checkout
am vertrauenswürdigen Event-Stand. Er prüft das begrenzte offizielle
`actions/python-versions`-Manifest auf dieselbe stabile CPython-Version und
das exakte Archiv für `ubuntu-26.04`/`x64`. Eine veröffentlichte Python-Version
allein reicht nicht: Fehlende oder ungültige Manifest-/Build-Metadaten lassen
den Resolver vor Candidate-Setup oder Veröffentlichung fehlschlagen. Diese
Workflow-Prüfung erhält die Updater-CLI und ihre JSON-Schnittstelle mit vier
Feldern.

`--check` löst und validiert einen Candidate ohne Dateien zu ändern. `--update`
ist dem Publisher vorbehalten, nachdem die unabhängige Validierung und die
Expected-Version-Neuauflösung bestanden haben. Versionssyntax gehört zum
getesteten Updater und wird nicht als Workflow-Regex dupliziert. Der Publisher
ist kein Updater für beliebige Python-Versionen: Er akzeptiert nur einen vom
Resolver validierten stabilen <code>3.15.N</code>-Patch, niemals einen
niedrigeren Patch, Prerelease, eine alternative Minor-Serie oder
unstrukturierte/HTML-Release-Daten.

Der Publisher verwendet den konstanten Branch
`automation/update-python-315` und den stabilen Titel
`chore(ci): propose Python 3.15 patch update`, den Marker
`<!-- modsecurity-conector-python-315-updater -->` und nur das Feld `python_version`
in `ci/tooling/project-versions.lock.json` samt seiner `.python-version`-Ansicht. Er erstellt einen Draft-PR nur, wenn weder passender Branch
noch PR existiert. Einen Branch verwendet er nur wieder, wenn genau ein
passender Same-Repository-Draft-PR existiert, dessen Titel, Marker, Head/Base
und deaktivierter Auto-Merge alle geprüft sind. Nach Prüfung seines historischen
Scopes baut er von aktuellem `origin/master` neu auf, staged nur
`ci/tooling/project-versions.lock.json` und `.python-version` und verwendet für einen verifizierten Ersatz-Branch die
exakte Form
`--force-with-lease=refs/heads/$UPDATE_BRANCH:$EXPECTED_REMOTE_TIP`. Er führt
nie einen unbedingten Force-Push, Default-Branch-Push, Merge oder Auto-Merge
aus.

Nur der Publisher liest `WORKFLOW_UPDATER_APP_CLIENT_ID` und
`WORKFLOW_UPDATER_APP_PRIVATE_KEY`; sein normales Job-Token bleibt read-only
und das App-Token fordert nie `Workflows`-, `Actions`- oder `Issues`-
Schreibrechte an. Der englische/deutsche PR-Body dokumentiert vorherige/
vorgeschlagene Version, Python.org-Metadaten-URL, Validierungs-Run-URL,
Framework-Quell-SHA, nur das Lock-Feld `python_version` samt `.python-version`-Ansicht, die
beibehaltene Python-3.15-Minor-Version und die Pflicht zu manueller Prüfung/
manuellem Merge.

Die unabhängige Validierungs-Stage ist die Evidence-Grenze für einen
vorgeschlagenen Patch; sie behauptet nicht, dass ein geplanter Lauf, Candidate,
Pull Request oder Merge stattgefunden hat. Solche Ergebnisse benötigen separat
beobachtete CI- und Delivery-Evidence.

### Schreibgeschützte Candidate-Validierung des Framework-Submodules

`update-submodules.yml` trennt die Candidate-Validierung von der
Veröffentlichung. Sein Validator installiert nach dem Python-Interpretervertrag
und vor Aufnahme der unveränderlichen Quellbasis dieselben Voraussetzungen
`build-essential apache2-dev libmodsecurity-dev` wie die normalen Quick-Check-
Jobs. Die ausgewählten Apache-Lebenszyklustests kompilieren mit echten Apache-/
APR-/ModSecurity-Headern und APR-Bibliotheken; ihre Assertions benötigen diese
Voraussetzungen. Werkzeuge und Header sind anschließend über die vorhandenen
schreibgeschützten Runtime-Mounts verfügbar. Der feste Wert
`APACHE_C_STANDARDS_OUT` zeigt auf `/external/build/apache-c-standards`, sodass
der Apache-C17-Check nicht seinen Standardausgabepfad unter dem fehlenden `/var`
verwendet. Kein zusätzliches Hostverzeichnis wird sichtbar oder beschreibbar.

Der Publisher synchronisiert seine festen Komponenten-Ziele zusammen mit exakt
zwei abgeleiteten Begleitdateien: `config/testing/active-cases.json` und
`reports/testing/test-selection-archive.generated.json`. Er lässt vor Änderungen
das vollständige Inventar zu und nimmt beide Begleitdateien in dieselbe
Rollback-Transaktion wie die primären Ziele auf. Nur vorhandene Quell-SHA-Felder
und `inventory_sha256` des Archivs dürfen sich ändern; vorhandene
`source_sha256`-Felder des Archivs dürfen ebenfalls nachgewiesenen Änderungen
registrierter Testquellen folgen. Fall-IDs, Selektoren, Profile, Quellpfade und
archivierte Definitionen bleiben fest. Eine getrennte Rekonstruktion mit
`--verify-companions --base` aus dem vertrauenswürdigen Master beweist vor dem
Staging die exakten primären und abgeleiteten Bytes und danach erneut mit
`--staged`. Geänderte Begleitdateien müssen reguläre `100644`-Dateien mit
Änderungsstatus `M` bleiben. Die bestehende Regel für exakt einen Updater-Commit
bestimmt weiterhin die Wiederverwendung eines offenen Update-Branches: Ein
manuell reparierter PR mit einem zusätzlichen Commit erfordert eine geprüfte
Integration, bevor der Branch automatisch wiederverwendet werden kann.

Sein Job `validate-submodule-update` erstellt ein frisches
`mktemp -d`-direktes Child
`/tmp/modsecurity-readonly-namespace.XXXXXX` unter dem sticky `/tmp`, setzt
dieses Parent anschließend exakt auf `root:modsecurity-validator` mit Modus
`0750` und übergibt es über das erforderliche Argument `--namespace-parent`.
Der vertrauenswürdige Launcher weist jede andere Topologie zurück: Das
übergebene Parent muss ein leeres, nicht-symlinktes direktes Child des
root-owned sticky `/tmp` mit genau diesem Owner und Modus sein.
Vertrauenswürdiges Root-seitiges Setup tritt danach in einen privaten Mount- und
PID-Namespace ein, setzt die Mount-Propagation auf `rprivate` und erstellt ein
frisches privates `tmpfs`-Jail. Es bind-mountet den Parent- und Framework-
Source-Tree einschließlich `.git` nicht-rekursiv und read-only bei `/source`
und bind-mountet nur das exakte Validator-Output-Child bei `/external`; dieses
ist der einzige für den Validator beschreibbare Ort. `/guard` ist ein
root-owned, nicht beschreibbarer logischer Guard. Der Jail-Root wird nach dem
Setup read-only remountet. Es stellt nur die read-only-Runtime-Verzeichnisse
`/usr`, `/bin`, `/sbin`, `/lib`, `/lib64` sowie nur die exakte
`actions/setup-python`-Runtime unter
`/opt/hostedtoolcache/Python/<version>/<architecture>` und das minimal
erforderliche read-only-`/etc`-Material bereit. Der Launcher akzeptiert nur
den aufgelösten nicht-symlinkten `<version>/x64`-Unterbaum und bind-mountet
genau diesen Unterbaum vor dem Start von Candidate-Code read-only. Das
Hosted-Runner-Quellverzeichnis darf permissive Host-Rechte haben, doch weder
der Host-`/opt`-Baum noch ein anderer Host-Alias sind im Jail verfügbar. Es
mountet ein frisches
read-only-`proc`-Dateisystem bei jailed `/proc` mit `nosuid,nodev,noexec` und
erstellt ein privates `/dev`, das nur `null` und `urandom` enthält.

Innerhalb des bereits read-only gemounteten `/usr` löst der Launcher die festen
Pfade `/usr/bin/gcc` und `/usr/bin/g++` auf und akzeptiert ihre finalen Targets
nur als ausführbare reguläre Dateien, die weiterhin unter diesem Mount liegen.
Er übergibt die aufgelösten Pfade über die expliziten Umgebungsvariablen `CC`
und `CXX` an den Candidate. `/etc/alternatives` wird absichtlich nicht
bereitgestellt; der Candidate kann einen Compiler daher nicht über den Host-
Alternatives-Mechanismus auswählen.

Der vertrauenswürdige Launcher betritt dieses Jail mit `chroot`, bevor
Candidate-Code ausgeführt wird. Er schließt geerbte Deskriptoren außer Standard-
Input, -Output und -Error vor dem Drop auf `modsecurity-validator`, sodass
vorgeöffnete Host-Verzeichnis- oder Dateideskriptoren die Pfad-Allowlist nicht
umgehen können. Der Candidate besitzt folglich keinen Hostpfad-Alias für
`/tmp`, `/var`, `/home`, `/root`, `/run`, `/sys` oder `/dev/shm`; Source und
Output sind nur über `/source` und `/external` verfügbar. Er ist PID 1 dieses
Namespace, und seine Beendigung wird verarbeitet, bevor der Namespace-
Lebenszyklus endet; dadurch bleiben keine Candidate-Nachzügler zurück.
Teardown verwendet weder Lazy-Unmount noch `rmtree`: Der Helper entfernt nur
seine exakten leeren Platzhalter mit nicht-rekursivem `rmdir`, und der
`EXIT`-Trap des Workflows verwendet für das vertrauenswürdige Namespace-Parent
ebenfalls nicht-rekursives `rmdir`; die Root-seitige Host-Verifikation folgt
außerhalb des Candidate-Namespace.

Der Root-Workflow ruft den vertrauenswürdigen Launcher über `sudo -n python3` auf.
Der Launcher setzt fail-closed `PR_SET_NO_NEW_PRIVS`, leert zusätzliche Gruppen,
wechselt zur GID und UID von `modsecurity-validator` und verwendet `execve` mit
einer ausdrücklich festgelegten Umgebung statt der geerbten Runner-Umgebung.
Im Namespace setzt der Candidate vor jeder Ausgabe `umask 077` und führt das
unveränderte `make quick-check` unter dieser dedizierten Identität ohne Login-
oder Sudo-Berechtigung aus.

Nach der Kandidatendatenprüfung und vor der Sandbox-Erstellung bereitet der
normale Runner PyYAML mit dem unveränderten vertrauenswürdigen Parent-
Abhängigkeitsinstaller im geschützten Modus `--ci-toolcache` vor. Er übergibt
`--framework-lock modules/ModSecurity-test-Framework/requirements-ci.lock`, um den
Kandidaten-Lock als Daten zu prüfen, und führt `python3 -m pip check` aus.
Jedes Quell- und Build-Tool-Artefakt bleibt hash-gepinnt. Die gewählte Runtime
wird anschließend wie bisher schreibgeschützt eingebunden. Im Jail importiert
das ursprünglich gewählte Python mit `-I` das vorbereitete reine Python-PyYAML
ohne Berücksichtigung von `PYTHONPATH`; fehlgeschlagener Import oder unerwartete
LibYAML-Erweiterung stoppt die Validierung vor `quick-check`. Im Validator-
Ausgabebaum werden weder Abhängigkeiten installiert noch Builder-Umgebungen
erstellt. Dessen strenge Rechte- und Escape-Link-Prüfungen bleiben unverändert.

Der Workflow gibt erfasstes Namespace-stdout bei Fehlern ebenso wie bei Erfolg
aus; stderr bleibt direkt sichtbar. Er erhält den ursprünglichen Fehlercode,
bevor er den Abschlussmarker prüft. Ein ausgegebener Marker kann einen
fehlgeschlagenen Kandidaten nicht erfolgreich machen. Root-seitige Quell-/
Ausgabeprüfung und beide Cleanup-Pfade laufen weiter nach ihren bestehenden
Gates. So bleiben bei künftigen Fehlern Test-/Compilerdiagnosen sichtbar, bevor
temporäre Ausgaben entfernt werden.

Dies ersetzt Host-Ahnen-ACL-Handling: Der Candidate erhält keinen Host-seitigen
Traverse- oder Lese-Grant nur, um `RUNNER_TEMP` zu erreichen. Parent, Framework
und unterstützte Ausgaben werden nur über diese Namespace-Views bereitgestellt;
Root-seitiges Source-Inventar und Root-seitige Output-Verifikation beschränken
legitime Ausgaben auf das exakte physische
`--write-root`/`external`-Containment. Der Validator behält seinen vorhandenen
Netzwerkzugriff; Abhängigkeitsdownloads erfolgen bei der vertrauenswürdigen
Runner-Vorbereitung. Diese Änderung ergänzt keine Netzwerk- oder Egress-Isolation.
Das Jail ist eine Grenze für Dateisystem und geerbte Deskriptoren und keine
Behauptung vollständiger Host- oder Kernel-Isolation.

Der Host-Checkout ist kein Lock-Target. Die historische Mutation zu
Root-eigenen Checkouts stammte aus den früheren rekursiven `_lock_tree`-Aufrufen
im Root-seitigen Preparer, nicht aus dem Framework-Gitlink selbst; ihr
historischer Kontext sind [PR #301](https://github.com/Easton97-Jens/ModSecurity-conector/pull/301)
und Merge-Commit `35c435483dcd637c7b9df0277bed34d6f94dc44d`. Der Preparer
validiert nun Pfadtopologie, Source-Links und Gitfiles, weist jeden aktiven
Mount strikt unterhalb des Host-Source-Roots ab, validiert die dedizierte
Identität und zeichnet das ursprüngliche Inventar auf, bevor er Candidate-
Output erzeugt. Er ruft kein `chown` oder `chmod` für Parent, Framework, `.git`
oder `.git/modules` auf; kein Owner, keine Group, kein Modus, Inhalt, Link oder
Git-Metadatum wird wiederhergestellt, weil nichts geändert wird. Der Namespace-
Runner wiederholt die Prüfung verschachtelter Source-Mounts unabhängig, bevor
er den nicht-rekursiven Source-Bind erstellt, sodass ein schreibbarer Submount
nicht unbemerkt unter dem Read-only-Bind sichtbar sein kann.

Das Inventar bleibt der fail-closed Source-Preservation-Nachweis. Jeder Eintrag
zeichnet relativen Pfad, Typ, Größe, UID, GID, Modus und Link-Anzahl auf;
reguläre Dateien enthalten zusätzlich SHA-256 und symbolische Links ihren
Link-Text. Das Inventar nach dem Candidate muss vor der Output-Validierung
exakt übereinstimmen. Damit erkennt die Prüfung Inhalts-, Owner-, Group-,
Rechte-, Link- und Link-Target-Änderungen, ohne selbst eine davon zu verursachen.
Die External-Output-Prüfung weist weiterhin Source-Hardlinks, entweichende
Links, Special Objects, fremde Owner und unsichere Modi ab.

Vor jeder fehlbaren Prepare-Operation erzeugt der Workflow einen frischen
`$RUNNER_TEMP/modsecurity-readonly-validation.XXXXXX`-Guard als direktes,
nicht-symlinktes Child mit festem Prefix, ändert nur diesen neuen Guard zu
`root:root` Modus `0711` und speichert seinen exakten Pfad im Step-Output. Der
Helper erzeugt die root-eigene Inventory-Datei mit Modus `0600` und das dem
Validator gehörende `external`-Child mit Modus `0700` innerhalb dieses Guards.
`sudo` ist auf Identity-Erzeugung, Ownership/Modus des privaten Guards,
Root-seitiges Inventory-Prepare/-Verify, Namespace-/Chroot-Setup und privaten
Cleanup beschränkt; Candidate-State-Validierung und beide `git diff --check`
Operationen laufen als normaler Runner-User.

Ein `if: always()`-Cleanup-Step ruft den `--cleanup`-Modus des Helpers auch
nach Candidate-, Inventory-, Namespace-, Parser- oder Contract-Fehlern auf.
Vor dem Entfernen verlangt er das exakte absolute direkte Child von
`RUNNER_TEMP`, das feste Prefix, keine Symlink-Komponenten, keine Überlappung
mit Parent, Framework oder Git-Metadaten und keinen aktiven Mount unter dem
Guard. Er öffnet den vertrauenswürdigen temporären Pfad Verzeichnis-Deskriptor
für Verzeichnis-Deskriptor und entfernt Einträge nur relativ zu geprüften
Deskriptoren ohne Symlinks zu folgen. Ein Cleanup-Fehler bleibt sichtbar und
kann einen vorherigen Sicherheitsfehler nicht in Erfolg umwandeln.

Diese Korrektur verhindert künftige Mutationen; sie repariert absichtlich
keinen bereits root-eigenen lokalen oder self-hosted Checkout. Diagnostiziere
zuerst einen konkreten Pfad read-only, zum Beispiel:

~~~sh
find /path/to/ModSecurity-conector -xdev \
  \( -uid 0 -o -gid 0 \) -printf '%M %u:%g %p\n'
~~~

Bestätige den vorgesehenen Checkout, den erwarteten lokalen Owner/die Group,
Mount-Topologie und Workspace-Policy, bevor ein Benutzer oder Administrator
eine bewusste pfadspezifische manuelle Reparatur vornimmt. Verwende kein
pauschales `chown -R`, `chmod -R`, ACL-Reset oder `git clean -fdx`; der
Workflow führt diese Operationen niemals aus.

Der Hosted-Run `31484727901` ist historische Failure-Evidence für den früheren
ACL-Precheck. Der Hosted-Run `31488072111` ist ebenfalls nur historische
Failure-Evidence: Auf `5d7d7bbbbb968aa9755d3c0c67a09d8acd651c77` waren Resolver
und Sandbox-Setup erfolgreich, aber der isolierte Quick Check scheiterte mit
fünf No-CRS-Normalisierungsfehlern an einer Runtime-Verzeichnis-
Traversierungsverweigerung. Der Publisher wurde übersprungen. Hier wird kein
erfolgreicher Rerun, Current-Head-Scan oder Delivery-Ergebnis für diese
historischen Failures behauptet.

Lokale Regressions- und Static-Contract-Evidence für diese Remediation wird
mit der Delivery-Arbeit aufgezeichnet; dieser Guide weist ihr keine finale Zahl
zu. Sie ist kein privilegierter Hosted-Mount- oder Validator-Identitäts-
Runtime-Nachweis. Ein begrenzter GitHub-hosted-`workflow_dispatch`
`validate_only`-Nachweis wurde in Run
[`31776302498`](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/31776302498)
auf dem exakten Head `c7bbc70bcf729d148a7d87f45ca352ae7247416b` beobachtet:
Validator-`make quick-check`, Postverification und Enforcement waren
erfolgreich. Der Publisher wurde übersprungen und erzeugte keinen Output-Pull-
Request, Commit oder Branch. Dies belegt kein SonarQube-Ergebnis, keinen
PR-Merge und keinen Abschluss des historischen Validator-Isolationsbefunds;
dieser wurde durch separat aufgezeichnete Exact-Head- und Protected-Master-
Evidence geschlossen.
Dies ist keine Evidence für diese neuere Source-Preservation-Korrektur.

Der manuelle `workflow_dispatch`-Input `validate_only: true` ist ein nicht
veröffentlichender Exact-Ref-Nachweis-/Revalidierungspfad mit genau zwei
vertrauenswürdigen Refs im kanonischen Non-fork-Parent-Repository
`Easton97-Jens/ModSecurity-conector`: dem reviewten Reparatur-Branch
`fix/ci-enforce-readonly-submodule-validation` vor dem Merge für seinen
Exact-Head-Nachweis sowie geschütztem Parent-`master` nach dem Merge dieser
Reparatur für die Sandbox-Revalidierung des resultierenden `master`; letzterer
erfordert zusätzlich GitHub `github.ref_protected == true`. Er ist keine
allgemeine Einrichtung zum Ausführen beliebiger nicht vertrauenswürdiger
Parent-Refs oder Pull Requests. Jeder erlaubte Pfad checkt
für Auflösung und Validierung den jeweiligen `github.sha` des Dispatch-Events
aus,
erzwingt den Validator-Lauf auch dann, wenn der aufgelöste Framework-Candidate
bereits dem dispatchten Parent-Gitlink entspricht, und schließt den Publisher
von der Ausführung aus. Er kann weder einen Gitlink-Branch noch einen Pull
Request erstellen oder aktualisieren.

Dies ist keine Sandbox für nicht vertrauenswürdige Parent-Pull-Requests/-Refs:
An beiden erlaubten Refs sind Parent-Workflow- und Helper-SHA vor dem
Root-seitigen Setup vertrauenswürdig, während der Framework-Candidate nicht
vertrauenswürdiger, durch die Sandbox regierter Code bleibt. Run `31776302498`
ist begrenzte funktionale Evidence nur für
`c7bbc70bcf729d148a7d87f45ca352ae7247416b`; er ist keine Evidence für
SonarQube, einen PR-Merge oder Finding-Abschluss. Die Zwei-Ref-Allowlist ist
eine Guardrail; der Master-Pfad muss zusätzlich `github.ref_protected == true`
erfüllen. Keine der Bedingungen schützt gegen einen feindlichen Writer im
selben Repository ohne Branch Protection oder Environment Approval.

Die Validierungs-only-Revalidierung auf geschütztem `master` ist nicht der
autorisierte Parent-Updater-Dispatch nach dem Merge. Dieser separate Dispatch
läuft auf `master` mit unverändert falschem `validate_only`, validiert den
aufgelösten Framework-Übergang vom vertrauenswürdigen Default Branch und darf
erst nach erfolgreicher Validierung in den begrenzten Publisher eintreten.
Keiner der Validate-only-Pfade erteilt Veröffentlichungsberechtigung oder
ersetzt diesen Updater-Dispatch nach dem Merge.

Diese Grenze ist bewusst enger als ein allgemeines Read-only-Job-Label: Der
vertrauenswürdige Root-Launcher konstruiert die feste Candidate-Umgebung ohne
geerbte Runner-Umgebung oder User Site und setzt `HOME`, Git-Konfiguration,
pip-Cache, Bytecode-Cache, Build, Logs und weitere Caches unter die schreibbare
Namespace-View des physischen Verzeichnisses `external`. Er setzt
`PR_SET_NO_NEW_PRIVS` vor dem Identity-Drop fail-closed, und der Candidate prüft
`NoNewPrivs: 1`. Vertrauenswürdiges Root-seitiges Setup verifiziert Mount-
Konstruktion und Lebenszyklus; Root-seitige Host-Verifikation prüft nach dem
Ende des Candidate-Namespace Parent-/Framework-Source-/Git-Zustand und die
physischen externen Ausgaben. Der Validator kann weder einen Gitlink noch einen
Pull Request veröffentlichen. Produktions-Schreibrechte bleiben ausschließlich
dem separaten Publisher-Job nach erfolgreicher Validierung vorbehalten; sie
werden weder dem Validator noch `make quick-check` erteilt.

Vor dem Candidate-Start zeichnet der Root-seitige Helper ein vollständiges
Source-Inventar der Parent- und Framework-Source-Trees auf. Jeder Eintrag
enthält Pfad, Typ, Größe, Modus, UID, GID und Link-Anzahl; reguläre Dateien
enthalten zusätzlich einen SHA-256-Digest und symbolische Links ihren Link-Text.
Nach `make quick-check` muss der Helper die exakte Gleichheit dieses Inventars
nachweisen und schlägt bei jeder Source-Tree-Mutation fail-closed fehl. Er scannt
außerdem den externen Tree des Validators fail-closed: Zulässig sind dem
Validator gehörende Directories und reguläre Dateien ohne Group-/Other-
Schreibrechte. Ein symbolischer Link für externe Ausgaben ist nur zulässig,
wenn er dem Validator gehört und sein Link-Text nicht leer, NUL-frei, relativ
ist und sich lexikalisch innerhalb des physischen Roots `external`
normalisiert. Der Verifier löst dieses Target nicht auf, führt kein `stat` aus
und dereferenziert es nicht. Er weist absolute Targets, auch in-root absolute
Targets, lexikalische Escapes zu Source-, Guard- oder anderen Pfaden, Special
Objects und Hard Links in den Source-Tree ab.

Diese enge Output-Regel modelliert nur die enthaltene relative Form im
Zusammenhang mit `checks/common.pem` im Hosted-Run `31496603345`. Der
Hosted-`validate_only`-Run `31776302498` auf dem exakten Head schloss
Validator-Quick-Check, Postverification und Enforcement erfolgreich ab, bleibt
aber auf diesen Run und Head begrenzt. Er ist kein SonarQube-Ergebnis,
PR-Merge, Delivery oder Beweis vollständiger Host-Isolation.
Der historische Validator-Isolationsbefund ist geschlossen; diese
Dokumentation behauptet kein neues Hosted-Ergebnis für die
Source-Preservation-Korrektur.

Dies beschreibt den implementierten Workflow-Vertrag und seine begrenzte lokale
Evidence, nicht Evidence für einen Hosted Run, einen Current-Head-Security-Scan,
ein veröffentlichtes Update oder einen Merge. Diese Ergebnisse benötigen
separat beobachtete Ausführungs-Evidence.

## Parent-CI-Go-Toolchain-Vertrag

Der zentrale <code>ci/tooling/project-versions.lock.json</code> ist die
Versionsautorität; die Root-<code>.go-version</code> ist sein generierter
Go-CI-Selector. Sie enthält eine exakte stabile numerische Release
<code>MAJOR.MINOR.PATCH</code>, aktuell <code>1.27.3</code>. Der
Trusted-Base-CodeQL-Selector löst die neueste offizielle stabile Release
unabhängig auf; seine zwei Go-Jobs verwenden ausschließlich die validierte Ausgabe:

~~~yaml
go-version: ${{ needs.trusted-go-version.outputs.version }}
check-latest: false
~~~

Die <code>go</code>-Direktiven der Module bleiben getrennte
Kompatibilitätsverträge; alle vier Go-Module benötigen die gepatchte
Mindestversion <code>1.26.9</code>. Der Komponenten-Updater erlaubt nur das
registrierte Envoy-Bundle: <code>google.golang.org/grpc v1.83.2</code>,
<code>golang.org/x/net v0.61.0</code>,
<code>golang.org/x/sys v0.49.0</code> und
<code>golang.org/x/text v0.43.0</code>. Die beiden letzteren erfüllen die
Anforderungen der gewählten x/net-Release. Protobuf bleibt <code>v1.36.11</code>.
Die ursprünglichen und zuvor registrierten Baselines dürfen unabhängig
aktualisiert werden; x/net wird auch bei bereits sicherem gRPC repariert.
Neuere sichere Pins bleiben erhalten. Andere ältere Versionen, Abhängigkeiten,
Pfade, Dateimodi und ungeprüfte Ziel-Checksummen werden zurückgewiesen.
<code>--apply-requirements</code> übernimmt vor <code>go mod tidy</code>
atomar nur freigegebene Manifest-Upgrades; der Candidate-Validator prüft danach
exakte Manifest-Bytes und vertrauenswürdige Checksummenpaare.

<code>.github/workflows/update-go-version.yml</code> folgt derselben
dreistufigen Trust-Grenze wie der Python-Updater:

| Job | Toolchain und Trust-Grenze | Erforderliches Verhalten |
| --- | --- | --- |
| <code>resolve-go-release</code> | Kanonische <code>.go-version</code> und eingecheckte Komponentenpolicy; <code>contents: read</code> | Ruft nur den exakten Go-Release-Endpoint <code>https://go.dev/dl/?mode=json</code> auf, weist Redirects sowie fehlerhafte oder zu große Metadaten zurück, akzeptiert die höchste stabile exakte numerische Release <code>MAJOR.MINOR.PATCH</code> und löst ausschließlich das feste Envoy-Komponenten-Bundle auf. |
| <code>validate-go-release</code> | Unabhängig aufgelöster Candidate-Checkout; <code>contents: read</code> | Löst den Candidate erneut auf, führt statischen Vertrag und fokussierte Tests aus, erzeugt den festen Komponenten-Candidate nur bei Freigabe, bindet dessen <code>go.mod</code>/<code>go.sum</code>-Hashes und validiert dann jedes tatsächliche Modul mit <code>GOTOOLCHAIN=local</code>, <code>go mod tidy -diff</code>, <code>go mod verify</code>, <code>go test -mod=readonly</code>, <code>go test -race -mod=readonly</code>, <code>go vet -mod=readonly</code> und <code>go build -mod=readonly</code>. Es kann weder auf eine heruntergeladene Go-Toolchain zurückfallen noch publizieren oder einen Remote-Branch verändern. |
| <code>create-go-update-pr</code> | Kanonisches Python für den begrenzten Updater; enger Publisher | Löst mit <code>--expected-version</code> erneut auf, regeneriert ausschließlich den unabhängig validierten Candidate und darf nur das Go-Feld in <code>ci/tooling/project-versions.lock.json</code>, dessen generierte <code>.go-version</code> und/oder <code>connectors/envoy/ext_proc/go.mod</code> plus <code>go.sum</code> ändern. Alle anderen Pfad-, Modus- und Content-Hashes weist er zurück, bevor er den repository-eigenen Draft PR auf <code>automation/update-go-release</code> erstellen oder sicher aktualisieren darf. Er hat nur Contents- und Pull-Requests-Write-Berechtigungen. |

Der Updater ist Python, weil der begrenzte, offline-testbare Release-Parser
eingechecktes Python ist. Jeder Go-Updater-Job verwendet daher zuerst die
vorhandene <code>.python-version</code> und den Interpretervertrag; die
No-ambient-interpreter-Regel bleibt erhalten, statt eine Bootstrap-Ausnahme
hinzuzufügen.

### Automatische Go-Abhängigkeitsupdates

`.github/dependabot.yml` prüft Go-Abhängigkeiten wöchentlich in den vier Parent-Modulen:

| Modulverzeichnis |
| --- |
| `/connectors/envoy/ext_proc` |
| `/connectors/traefik/response_observer` |
| `/connectors/traefik/native_middleware` |
| `/connectors/traefik/composite_middleware` |

Versionsvorschläge haben sieben Tage Cooldown und den konfigurierten Wert
`open-pull-requests-limit: 5`; ein repositoryweites PR-Limit wird nicht behauptet.
Sicherheitsupdates übernehmen diesen Cooldown nicht. Bestehende
Python-Updates bleiben konfiguriert; Action-Updates bleiben beim eigenen
Workflow-Tool-Updater. Dependabot schlägt Änderungen an Modulmanifesten und
Checksummen zur Prüfung und CI-Validierung vor. Die Einstellungen wirken auf dem
Default-Branch; dieser Auftrag mergt keine Dependency-PRs und belegt keine
Live-Veröffentlichung durch den Bot.

Die festen `approved_minimums` im Go-Updater sind geprüfte Sicherheitsmindeststände,
kein Latest-Release-Feed. Der Resolver erhält neuere Versionen bereits;
Regressionen decken zukünftige und gemischte Bundles ohne Downgrade ab. Die
Aktualisierung der tatsächlichen Abhängigkeiten der vier Module über diese
Mindeststände hinaus übernimmt Dependabot.

### Candidate-Validierung

<code>.github/workflows/validate-go-candidate.yml</code> validiert den gewählten
PR-Head mit ausschließlich lesenden Contents-Berechtigungen, ohne Credentials
und ohne Veröffentlichungspfad. Seine Vier-Modul-Matrix führt Tidy,
Checksummenprüfung, Tests, Vet, Build und Race-Tests mit
<code>GOTOOLCHAIN=local</code> aus. Native CGo-Builds bleiben ein separater
Connector-Check. Der privilegierte Updater checkt weiterhin ausschließlich den
vertrauenswürdigen Default-Branch aus und darf nach fehlgeschlagener Validierung
nichts veröffentlichen. Ein erfolgreicher Default-Branch-Dispatch benötigt
separat beobachtete Evidence.


## Abgeleitete Wartungsmetadaten und offene Voraussetzungen

Wartung darf genau zwei Begleitdateien ableiten: `config/testing/active-cases.json` (nur vorhandene SHA-Felder) und `reports/testing/test-selection-archive.generated.json` (nur `inventory_sha256`). Selektoren, Fälle, Profile, Quellpfade und Subtestmetadaten dürfen sich dadurch nicht ändern. Rekonstruktion aus vertrauenswürdiger Basis muss vor Staging, Veröffentlichung oder Wiederverwendung exakte Bytes und regulären Stage-0-Modus `100644` reproduzieren. Die primäre Allowlist des Actions-Publishers bleibt unverändert. Drei fokussierte Regressionen bestehen jetzt: Ein zukünftiges Go-Minor 1.28 ist zulässig, Rollback erhält fremde Änderungen einer Begleitdatei und stellt eigene Begleitdateien größer als 4 KiB wieder her.

Vier `go.mod`-Deklarationen sowie `requirements-ci.lock`, `requirements-ci-build.lock`, `requirements-dev.txt` sind sieben nicht ausführbare Abhängigkeitsdeklarationen, keine Collector-Quellbindungen. Go-Modul-/Sum-Dateien und die drei Requirements bleiben durch tatsächliche Build-Identität und Quell-Snapshots vor/nach dem Lauf gebunden. Dies vermeidet Metadaten-Churn durch Dependency-Updates, ohne Controller- oder ausführbare Codebindungen zu entfernen.

Das Sonar-Jobbudget beträgt für die ausdrücklich größere Auswahl nun 120 statt 45 Minuten; einzelne 600-Sekunden-Grenzen und die Ein-Sekunden-Timingassertion bleiben unverändert. Beobachtete Profile verringerten 429 AST-Parses auf 41 und 6841 Quell-Lesezugriffe auf wenige Hundert. Die frühere Messung von 15,723 s hatte neun gleichzeitige Workloads, die spätere mit 1,788 s erfolgte im Leerlauf: Diese unterschiedlichen Bedingungen belegen keinen kontrollierten Geschwindigkeitsgewinn.

Nach der Fertigmeldung des Nutzers listen beobachtete Dependabot-Secret-Metadaten genau einen Namen: `SONAR_TOKEN`. Der frühere Zustand ohne Namen/mit offener Secret-Einrichtung ist historisch und auf Metadatenebene erledigt. Kein Tokenwert wurde gelesen; weder Live-Bot-Authentifizierung noch ein erfolgreicher Dependabot-PR werden behauptet. Dieser Ausführungsnachweis benötigt weiterhin separat autorisierte Wartungsprüfungen am Default-Branch; die aktuelle PR-Authentifizierung ist ein getrenntes Ergebnis. [GitHubs Regeln für Dependabot auf Actions](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-on-actions) beschreiben diesen getrennten Secret-Kontext. Diese Dokumentation ändert weder Secrets noch Provider-Einstellungen.

## Compiler- und Linker-Variablen

Verwenden Sie Standard-Compiler-Umgebungsvariablen nur, wenn die lokale
Toolchain sie erfordert. Die Root-Defaults sind:

| Variable | Pflicht | Root-Default | Beispiel | Auswirkung / Sicherheit |
|---|---:|---|---|---|
| <code>PYTHON</code> | nein | lokal das verwaltete <code>.venv/bin/python</code>, bei Bedarf von <code>make python-env</code> bereitgestellt; in CI <code>.venv/bin/python</code>, falls vorhanden, sonst <code>python3</code> | <code>PYTHON=python3</code> | Wählt Python-Interpreter für Skripte; ein expliziter Wert wird nicht bereitgestellt; vertrauenswürdiges Executable verwenden |
| <code>PYTHON_ENV_ROOT</code> | nein | leer (Umgebung im Checkout) | <code>PYTHON_ENV_ROOT="/srv/build/python-envs"</code> | Hält die verwalteten Umgebungen außerhalb des Checkouts; siehe [Variablenreferenz](../reference/variables.de.md) |
| <code>MSCONNECTOR_C_STD</code> | nein | <code>c17</code> | <code>MSCONNECTOR_C_STD=c23</code> | Wählt Common-Helper-C-Profil; nicht unterstützte optionale Profile können übersprungen werden |
| <code>MSCONNECTOR_CFLAGS</code> | nein | <code>-std=$(MSCONNECTOR_C_STD) -Wall -Wextra -Werror</code> | <code>MSCONNECTOR_CFLAGS="-std=c17 -Wall -Wextra -Werror"</code> | Flags für Common-Helper-Checks; Quoting erhalten |
| <code>CC</code>, <code>CXX</code> | nein | Shell-/Toolchain-Default | <code>CC=clang</code> | Wählen vertrauenswürdige C/C++-Compiler |
| <code>CPPFLAGS</code>, <code>CFLAGS</code>, <code>CXXFLAGS</code>, <code>LDFLAGS</code>, <code>LIBS</code> | nein | kein Root-Default | <code>CFLAGS="-O2"</code> | Fügt Compile-/Link-Eingaben hinzu; nicht vertrauenswürdige Flags können den Build ändern |
| <code>PKG_CONFIG_PATH</code>, <code>LD_LIBRARY_PATH</code>, <code>PATH</code> | nein | Shell-Default | <code>PKG_CONFIG_PATH="/srv/prefix/lib/pkgconfig"</code> | Ändert Tool-/Library-Discovery; auf vertrauenswürdige Pfade beschränken |

Die Schreibweise <code>$(MSCONNECTOR_C_STD)</code> oben ist eine
Make-Variablenreferenz, kein Shell-Kommando. Das Makefile löst sie vor dem
Ausführen eines Rezepts auf. Vollständige Formate, Defaults und
Framework-weitergereichte Source-Variablen stehen unter
[Konfigurationsvariablen](../reference/variables.de.md).

## Lokale C/C++-Diagnostik

Integrationsstufe 1 stellt eine reproduzierbare lokale C17/C++17-
Diagnosegrundlage bereit. Sie ist ausschließlich eine Source- und
Contract-Prüfung: Sie bereitet weder Runtime-Komponenten vor noch lädt oder
installiert sie Tools und beansprucht keine Runtime-, Production-, CRS- oder
Connector-Release-Evidence.

### Toolvoraussetzungen und Blockierungsstatus

Vor einer Diagnoseerfassung <code>make check-analysis-tools</code> ausführen.
Das Target gibt die tatsächlich ausgewählten Pfade und Versionen von
<code>CC</code>, <code>CXX</code>, <code>clangd</code> und Bear aus. Vor der
advisory Baseline <code>make check-clang-analysis-tools</code> ausführen; es
meldet unabhängig die ausgewählten Tools <code>clang-tidy</code>,
<code>clang</code> und <code>clang++</code>. Keines der Targets installiert,
lädt oder bereitet einen Ersatz vor.

Die advisory Baseline benötigt einen markierten, beschreibbaren
<code>CODEX_TEMP_ROOT</code> mit seinem Kind <code>tmp/</code>, mindestens 5 GiB
freiem Speicher sowie eine externe C17/C++17-Compilation-Database unterhalb
dieses Roots. Sie weist relative, im Checkout liegende, aus Symlinks
ausbrechende oder anderweitig unsichere CDB-/Ausgabepfade vor dem Erzeugen von
Ausgaben zurück. Fehlende Tools oder Voraussetzungen liefern Exit-Code
<code>77</code>; ungültige oder unsichere Parameter liefern Exit-Code
<code>2</code>; ein anderer Nicht-null-Exit-Code bedeutet einen technischen
Analysefehler.

Die Baseline fügt weder eine <code>.clang-tidy</code>- noch eine
<code>.clangd</code>-Datei hinzu. Sie verwendet eine explizite Inline-Tidy-
Konfiguration, wendet weder <code>--fix</code>, <code>--fix-errors</code>,
<code>--fix-notes</code> noch <code>--export-fixes</code> an und fügt keine
<code>NOLINT</code>-Einträge, Sanitizer-Flags, Production-Binary-Flags, ein
CI-Gate oder eine Workflow-Änderung hinzu.

### Capture- und C++17-Evaluator-Targets

| Target | Erforderliche lokale Eingabe | Ergebnis und Grenze |
|---|---|---|
| <code>make compile-db-nginx-c17</code> | Absolutes externes <code>COMPDB_OUTPUT</code>; vorhandene NGINX- und libmodsecurity-Header | Bear erfasst den direkten Compilerprozess von <code>check-nginx-c17</code>. Er deckt die in <code>connectors/nginx/config</code> deklarierten NGINX- und Common-Quellen einschließlich <code>common/src/late_intervention.c</code> ab. |
| <code>make check-targeted-evaluator-cpp17</code> | Absolutes externes <code>CPP_BUILD_ROOT</code>, <code>MODSECURITY_INCLUDE_DIR</code> und <code>MODSECURITY_LIB_DIR</code>; optionales absolutes <code>MODSECURITY_LIB_FILE</code> | Kompiliert nur <code>common/scripts/modsecurity_targeted_eval.cc</code> mit <code>-std=c++17 -Wall -Wextra -Werror</code>. Das lokale Binary wird nicht ausgeführt und ist kein Production-Artefakt. |
| <code>make compile-db-cpp17</code> | Dieselben C++17-Eingaben sowie dasselbe externe <code>COMPDB_OUTPUT</code> | Bear erfasst den echten Evaluator-Compilerprozess und führt dessen C++17-Eintrag atomar mit einer gültigen bestehenden Datenbank zusammen. Es wird kein Compilerkommando erfunden. |
| <code>make check-clangd-c17</code> | Ein zusammengeführtes externes <code>COMPDB_OUTPUT</code> mit NGINX-, Common- und Evaluator-Einträgen | Validiert die Datenbank und prüft je eine repräsentative NGINX-, Common- und C++17-Translation-Unit mit <code>clangd --check</code>. Es werden keine Fixes angewendet; Konfiguration, Background-Indexing, Clang-Tidy und clangd-Tweaks sind deaktiviert. |

### Advisory-Clang-Analysebaseline

| Target | Erforderliche lokale Eingabe | Ergebnis und Grenze |
|---|---|---|
| <code>make check-clang-analysis-tools</code> | Vertrauenswürdige Tools <code>clang-tidy</code>, <code>clang</code> und <code>clang++</code> auf <code>PATH</code> oder die entsprechenden Executable-Overrides | Meldet die ausgewählten Versionen, ohne Analyseausgaben zu erzeugen. Ein fehlendes Tool liefert <code>77</code>. |
| <code>make clang-tidy-baseline</code> | Absolutes <code>COMPDB_OUTPUT</code> und absolutes <code>ANALYSIS_OUTPUT</code>, beide unterhalb des markierten <code>CODEX_TEMP_ROOT</code> | Führt <code>clang-tidy</code> für jede validierte C17/C++17-Translation-Unit mit dem expliziten Profil <code>-*,bugprone-*,cert-*</code> aus. Schreibt Rohlogs und <code>clang-tidy-baseline.json</code> nur unterhalb von <code>ANALYSIS_OUTPUT</code>. |
| <code>make clang-analyzer-baseline</code> | Dieselben sicheren CDB-/Ausgabepfade | Ersetzt CDB-Compiler-Driver durch <code>clang</code> oder <code>clang++</code>, entfernt ausgabeschreibende Argumente und führt direkt <code>clang --analyze</code> mit dem Profil <code>core,unix,security,cplusplus,deadcode</code> und einer eigenen SARIF-Ausgabe aus. Schreibt <code>clang-analyzer-baseline.json</code>. Es benötigt kein <code>scan-build</code>. |
| <code>make clang-analysis-baseline</code> | Dieselben sicheren CDB-/Ausgabepfade | Führt beide advisory Pfade aus und schreibt ein normalisiertes <code>clang-analysis-baseline.json</code> sowie laufbezogene Rohlogs unterhalb von <code>ANALYSIS_OUTPUT</code>. |

Der Runner validiert, dass CDB-Einträge eindeutige, getrackte Repository-C/C++-
Quellen mit dem erforderlichen C17/C++17-Flag benennen, bevor er ein Ergebnis
schreibt. Er staged eine bereinigte Compilation-Database und entfernt nach der
Invocation nur dieses runner-eigene Staging-Kind; ein vom Aufrufer geliefertes
<code>ANALYSIS_OUTPUT</code> entfernt er nie rekursiv. Er erstellt vor und nach
jedem Lauf Snapshots der CDB, der analysierten Source-Inhalte und des
Arbeitsbaumstatus. Ein veränderter Snapshot ist ein technischer Fehler;
bereits vorhandene unabhängige Arbeitsbaumänderungen dürfen unverändert bleiben.

Das normalisierte JSON enthält immer CDB-SHA-256, Toolpfade und -versionen,
angeforderte und aktive Tidy-Checks, den direkten Static-Analyzer-Weg,
Translation-Unit-Zahlen, Rohartefakt-Referenzen, Findings, technische Fehler,
Read-only-Verifikation und null-inklusive Klassifikationssummen. Eine technisch
vollständige Baseline liefert <code>0</code>, auch wenn Findings vorhanden sind.
Die einzigen Klassifikationswerte sind:

~~~text
confirmed_bug
needs_validation
possible_security_candidate
false_positive
third_party_header
intentional_pattern
out_of_scope
~~~

Tool-Diagnosen sind Triage-Eingaben, kein automatischer Beweis.
Repository-Diagnosen beginnen normalerweise als <code>needs_validation</code>;
CERT-/Security-orientierte Checks können
<code>possible_security_candidate</code> sein; externe Header sind
<code>third_party_header</code>; externe Nicht-Header-Lokationen sind
<code>out_of_scope</code>. Die Baseline markiert ein Finding nie automatisch
als bestätigten Bug, False Positive oder beabsichtigtes Muster. Ein
<code>possible_security_candidate</code> ist ausdrücklich unbestätigt und
benötigt separate Codex-Security-Validierung, bevor eine Security-Schlussfolgerung
oder Source-Änderung erfolgt.

Jede Erfassung filtert generierte Probes und externe kopierte Quellen, behält
nur getrackte Checkout-Translation-Units, validiert C17/C++17 und
<code>-Wall -Wextra -Werror</code>, dedupliziert nach Translation-Unit und
veröffentlicht per atomarem Replace. Eine fehlgeschlagene Erfassung oder
Validierung lässt ein bestehendes <code>COMPDB_OUTPUT</code> unverändert. Der
Ausgabepfad und jeder erfasste Compiler-Output müssen absolut und außerhalb
des Checkouts liegen.

Einen externen Analyse-Root statt des ausgecheckten lokalen
<code>compile_commands.json</code> verwenden; der Root-Dateiname und
<code>/.cache/clangd/</code> werden absichtlich von Git ignoriert. Für eine
vollständige C17/C++17-Datenbank zuerst NGINX erfassen und dann C++17 in
dieselbe Datei zusammenführen:

~~~sh
make check-analysis-tools
make compile-db-nginx-c17 COMPDB_OUTPUT="/abs/analysis/nginx/compile_commands.json"
make check-targeted-evaluator-cpp17 \
  CPP_BUILD_ROOT="/abs/build/cpp-evaluator" \
  MODSECURITY_INCLUDE_DIR="/abs/libmodsecurity/include" \
  MODSECURITY_LIB_DIR="/abs/libmodsecurity/lib"
make compile-db-cpp17 \
  COMPDB_OUTPUT="/abs/analysis/nginx/compile_commands.json" \
  CPP_BUILD_ROOT="/abs/build/cpp-evaluator-cdb" \
  MODSECURITY_INCLUDE_DIR="/abs/libmodsecurity/include" \
  MODSECURITY_LIB_DIR="/abs/libmodsecurity/lib"
make check-clangd-c17 COMPDB_OUTPUT="/abs/analysis/nginx/compile_commands.json"
~~~

<code>compile-db-cpp17</code> erhält gültige NGINX-Zeilen und ersetzt nur eine
passende Evaluator-Zeile; es kann daher auch vor der NGINX-Erfassung laufen.
Eine Datenbank mit nur einer Sprache ist weiterhin für ihr Capture-Target
gültig, aber <code>check-clangd-c17</code> schlägt eindeutig fehl, bis beide
erforderlichen Abdeckungsmengen vorhanden sind.

Für die advisory Pfade einen markierten externen Codex-Temp-Root verwenden. Die
CDB ist eine Eingabe aus den obigen Erfassungsschritten; die Baseline erfasst
sie nicht erneut und verändert sie nicht:

~~~sh
export CODEX_TEMP_ROOT="/abs/marked-codex-temp-root"
export TMPDIR="$CODEX_TEMP_ROOT/tmp"
export ANALYSIS_ROOT="$CODEX_TEMP_ROOT/analysis"
export COMPDB_OUTPUT="$ANALYSIS_ROOT/final-cpp-diagnostics/compile_commands.json"

make check-clang-analysis-tools

make clang-tidy-baseline \
  COMPDB_OUTPUT="$COMPDB_OUTPUT" \
  ANALYSIS_OUTPUT="$ANALYSIS_ROOT/clang-baseline/tidy"

make clang-analyzer-baseline \
  COMPDB_OUTPUT="$COMPDB_OUTPUT" \
  ANALYSIS_OUTPUT="$ANALYSIS_ROOT/clang-baseline/analyzer"

make clang-analysis-baseline \
  COMPDB_OUTPUT="$COMPDB_OUTPUT" \
  ANALYSIS_OUTPUT="$ANALYSIS_ROOT/clang-baseline/combined"
~~~

Diese erste Stufe besitzt keine Compilation-Database-Abdeckung für Apache,
HAProxy, Envoy, Traefik oder lighttpd. Sie führt keinen Connector-Traffic aus,
untersucht keine Runtime-Artefakte, verändert keine Product-Source, ändert das
Framework oder sein Submodul nicht und begründet keine Production- oder
Runtime-Freigabe.

## Cache- und Source-Provisionierung

<code>CACHE_ROOT</code> verwendet standardmäßig
<code>VERIFIED_RUN_ROOT/cache-v2</code> und
<code>CONNECTOR_COMPONENT_CACHE</code> dessen Kind <code>shared</code>.
Beide sind nach dem Ableiten absolute Cache-Pfade. Der Cache ist
wiederverwendbare Eingabe, keine kanonische Evidence.

Wählen Sie vor der Vorbereitung einen isolierten Elternpfad:

~~~sh
make prepare-runtime-components VERIFIED_RUN_PARENT="/srv/modsecurity-work"
~~~

<code>VERIFIED_RUN_PARENT</code> ist optional; der Root wählt
<code>RUNNER_TEMP</code>, dann <code>TMPDIR</code>, dann den dokumentierten
Fallback <code>&lt;system-temporary-root&gt;</code>, wenn die Variable leer
ist. <code>&lt;system-temporary-root&gt;</code> bezeichnet den temporären
System-Fallback der Runtime; es ist ein Dokumentationsplatzhalter und ändert
keinen eingecheckten Runtime-Default. Das Beispiel ist ein empfohlener lokaler
Wert, kein Repository-Default. Setzen Sie
<code>SKIP_RUNTIME_COMPONENT_PREPARE=1</code> nur, wenn bereits ein gültiger
invocation-lokaler Snapshot und kompatibler Cache existieren. Dies bedeutet
nicht „fehlende Dependencies überspringen“.

Fortgeschrittene Source-/Provenance-Werte wie <code>HAPROXY_SOURCE_URL</code>,
<code>HTTPD_SHA256</code>, <code>NGINX_SOURCE_GIT_REF</code> und
<code>MODSECURITY_V3_GIT_REF</code> sind Framework-weitergereicht. URLs,
Revisionen, Checksums und Source-Pfade ändern die Provisionierungsidentität und
können Rebuilds auslösen. Sie ändern keine Connector-Capability und promoten
kein Ergebnis.

### Layout der Fünf-Connector-No-CRS-Baseline

Der sichtbare Aufrufer <code>all-connectors-no-crs.yml</code> ist auf seinen
Zeitplan oder einen repository-autorisierten manuellen Dispatch begrenzt. Er
übergibt ausschließlich die fest verdrahtete Eingabe <code>no-crs</code> an
<code>reusable-five-connectors-profile.yml</code>. Beide Workflows verwenden
nur lesende Repository-Berechtigungen und haben keinen Pull-Request-Trigger.

Das wiederverwendbare Profil besitzt genau eine geschlossene, autoritative
Connector-Zuordnung: Apache, HAProxy, Envoy, Traefik und lighttpd. Ein
Profilwert oder eine Connector-Zeile außerhalb dieser Zuordnung wird
abgewiesen, bevor Profilevidence entstehen kann. NGINX ist nicht Teil dieser
Baseline und dieser Workflow behauptet kein NGINX-Ergebnis. Jede Ausführung
verwendet private gleichrangige Roots <code>build</code>, <code>evidence</code>,
<code>runs</code>, <code>run-logs</code> und <code>cache-v2</code> unter
<code>$RUNNER_TEMP/ModSecurity-conector-verified</code>. Veränderbare Build-,
Cache- und Log-Daten liegen deshalb außerhalb des kanonischen Evidence-Roots.

Für jeden ausgewählten Connector zeichnet der Finalizer sein vorhandenes
begrenztes Ergebnis und einen Profile-Receipt auf, der an Profil, Connector,
Run-ID, Parent-Commit, Framework-Commit und den Cleanup-Status gebunden ist.
Das Aggregate akzeptiert genau ein gültiges Ergebnis und einen Receipt für
jeden der fünf Namen. Dies ist ein Evidence-Vertrag, keine Aussage, dass ein
gehosteter Runtime-Lauf bestanden hat.

#### Capability-Audit und Erweiterungsvertrag für zukünftige Profile

Das Profil <code>no-crs</code> wählt die vorhandenen HTTP/1.1-Routen und ihre
deklarierten Integrations-/Phase-4-Grenzen: Apache
<code>native-httpd-module</code>, HAProxy <code>spoe-spop-agent</code>, Envoy
<code>http-ext-authz-service</code>, Traefik
<code>http-forwardauth-service</code> und lighttpd
<code>native-lighttpd-plugin</code>. Diese Auswahl behauptet weder CRS noch
MRTS, Produktionsreife, eine vollständige Connector-Matrix, HTTP/2, HTTP/3
oder nicht beobachtetes Response-Verhalten.

Ein zukünftiges Profil muss eine explizite geschlossene Zuordnung und passende
Validierung für Connector-Menge, Capability-Felder, Receipt-Schema,
Aggregations-Erwartungen, Tests und englische/deutsche Dokumentation ergänzen.
Es muss für unbekannte Profile und nicht unterstützte Zeilen geschlossen
fehlschlagen. Es kann nicht allein durch Wiederverwendung dieses No-CRS-
Workflows CRS-, MRTS- oder Full-Lifecycle-Abdeckung erhalten.

## Ausgewählte Build-Routen

| Connector | Build-Target | Ausgewähltes Full-Lifecycle-Profil | Build-/Integrationshinweis |
|---|---|---|---|
| Apache | <code>build-apache</code> | <code>native-httpd-module</code> | Native httpd-Modulroute; APXS- und Host-Eingaben werden getrennt provisioniert/geprüft |
| NGINX | <code>build-nginx</code> | <code>native-nginx-http-module</code> | Native NGINX-HTTP-Modulroute; Modul-, Prefix- und Worker-Pfade bleiben Host-spezifisch |
| HAProxy | <code>build-haproxy</code> | <code>native-htx-filter</code> | Native HTX-Filterroute; Source-/Build-Präsenz ist kein Response-Body-Claim |
| Envoy | <code>build-envoy</code> | <code>ext_proc</code> | Streamed-External-Processing-Route; ein alternativer ext_authz-Helper ist nicht stillschweigend die ausgewählte Route |
| Traefik | <code>build-traefik</code> | <code>native-middleware</code> | Native Middleware-Route mit lokalem UDS-Service; forwardAuth-Compatibility-Helper bleiben getrennt |
| lighttpd | <code>build-lighttpd</code> | <code>patched-native</code> | Gepatchte Native-Host-/Modulroute; Patch-/Build-Erfolg ist kein Full-Lifecycle-Nachweis |

Die Profilwerte werden von Full-Lifecycle-Targets geliefert. Setzen Sie
<code>FULL_LIFECYCLE_HOST_PROFILE</code> nicht manuell, um einen direkten oder
Compatibility-Build umzubenennen.

## Troubleshooting

| Symptom | Bedeutung | Sichere nächste Aktion |
|---|---|---|
| <code>BLOCKED: FRAMEWORK_ROOT is missing</code> / Exit <code>77</code> | Submodule-/Framework-Pfad ist nicht verfügbar | Submodule initialisieren oder <code>FRAMEWORK_ROOT</code> auf einen vertrauenswürdigen vorhandenen Framework-Checkout setzen |
| Build-Root wird abgewiesen | Ausgabe liegt im Checkout oder ist anderweitig unsicher | <code>BUILD_ROOT</code> oder <code>VERIFIED_RUN_PARENT</code> auf absoluten externen beschreibbaren Pfad setzen |
| Component Preparation fehlt | Cache/Snapshot fehlt oder Vorbereitung wurde übersprungen | <code>make prepare-runtime-components</code> ohne Skip-Flag ausführen |
| Compiler-Profil übersprungen | Optionales C-Profil ist nicht verfügbar | Dokumentierten Default-C17-Check verwenden oder Compiler mit optionalem Profil installieren |
| Config-Check schlägt fehl | Build, Host-Konfiguration oder Eingabedatei ist ungültig | Passendes Build-Target ausführen, sanitisiertes Log prüfen und dokumentierte Variablen verifizieren |

Kopieren Sie keine Roh-Logs mit Cookies, Authorization-Headers, TLS-Private-
Keys oder anderen sensitiven Werten in Issues oder kanonische Evidence.
