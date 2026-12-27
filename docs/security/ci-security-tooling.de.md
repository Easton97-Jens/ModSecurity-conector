# CI-Sicherheitswerkzeuge

**Sprache:** [English](ci-security-tooling.md) | Deutsch

## Geltungsbereich

Dieses Dokument beschreibt CI-Kontrollen des Repositorys. Es belegt keine
Runtime-Sicherheit, Connector-Korrektheit oder Produktions-Sicherheitszertifizierung.

## Unveränderliche Action- und Tool-Provenienz

Jede Remote-Action-Referenz in `.github/workflows/` ist auf einen
unveränderlichen Commit-SHA festgelegt; der stabile Release-Tag steht als
Kommentar dabei. Revalidierungsdatum, offizieller Upstream, Release-Version,
unveränderlicher Commit, Binary-Release-Asset, SHA-256-Digest, Lizenz,
Zweck und minimale Berechtigungen stehen in `ci/tooling/security-tools.lock.yml`.

`ci/tools/fetch_security_tool.py` akzeptiert nur das festgehaltene offizielle
Release-Asset, prüft den SHA-256-Digest vor dem Entpacken, weist absolute und
Traversal-Archivpfade zurück und extrahiert genau eine deklarierte Executable.
Das Tool installiert keine Abhängigkeiten und verändert keine Repository-Dateien.

### Laufprivate lokale Installation

Für lokale Läufe installiert `ci/tools/ensure-security-tools.py` jedes gelockte
Release-Werkzeug zur Laufzeit nach `$RUNNER_TEMP/security-tools`
(Verzeichnismodus `0700`), den Ort, den die checksum-geprüften Scanner-Checks
lesen. Jedes an das Framework delegierte Root-Makefile-Target führt es zuerst
aus, wenn `SECURITY_TOOLS_AUTO=1` (Default außerhalb von CI) und `RUNNER_TEMP`
gesetzt sind; `make security-tools` führt es ausdrücklich aus und schlägt bei
jedem fehlenden Werkzeug fehl. Ein Stempel neben jeder Binary hält den
Lock-Eintrag fest, der sie erzeugt hat; eine fehlende, geänderte, verlinkte oder
ungestempelte Binary wird atomar über ein Staging-Verzeichnis ersetzt, und
außerhalb dieses Verzeichnisses wird nichts installiert. Im automatischen
Schritt wird ein nicht installierbares Werkzeug als Warnung gemeldet, und die
Checks, die es benötigen, schlagen mit ihrer eigenen Meldung fehl. CI-Workflows
holen ihre Werkzeuge weiterhin ausdrücklich; der Helper läuft dort nicht.

Das Root-Makefile exportiert `RUNNER_TEMP` an den Helper. Direkte Aufrufer müssen
dasselbe absolute Laufverzeichnis in der Umgebung konfigurieren und dessen
Kind `security-tools` als `--destination` übergeben. Der Helper prüft die
kanonische Gleichheit und die Checkout-Grenze, bevor er das konfigurierte
Kindverzeichnis für Schreibzugriffe verwendet.

## Eingeschränkter Workflow-/Tool-Updater

`.github/workflows/update-workflow-tools.yml` behält `resolver`, `validator`,
`publisher` und `outcome` als getrennte Jobs. Die ersten beiden Jobs sind
read-only; der Publisher erhält erst nach Candidate- und Proposed-Tree-
Validierung einen kurzlebigen, auf das Repository begrenzten GitHub-App-Token.
Er erstellt ausschließlich Draft-Pull-Requests und erst nach expliziten Pfad-,
Symlink-, Staging-Scope- und Candidate-SHA-256-Prüfungen.

Nur der Resolver-Schritt und die erneute Metadatenauflösung des Publishers
erhalten einen jobbezogenen read-only `github.token` für Repository-Metadaten
an `https://api.github.com`. Git- und PR-Veröffentlichung behalten ihren
GitHub-App-Token. Redirects werden vor
dem Folgen abgewiesen; Binärartefakte lädt ein separater Client ohne diesen
Header. Lokale Metadatenauflösung akzeptiert optional `GITHUB_TOKEN` und verwendet
ohne diesen anonyme Anfragen. Vertragsassertions binden Workflow-Referenzen an
den exakten SHA und Tag im zentralen Lock, sodass ein älteres fest kodiertes
Release keinen gültigen Wartungskandidaten abweisen kann.

Die Workflow-Wartung hat genau einen Besitzer: Dependabot verwaltet hier keine
`github-actions`. Der Updater löst jeden automatisch aktualisierbaren Lock-Eintrag als Einheit auf,
aktualisiert jeden passenden Action-Suffix (einschließlich aller
`github/codeql-action`-Komponenten) und die zentrale Lockdatei in einem
Kandidaten, validiert den vollständigen Proposed Tree und erstellt höchstens
einen passenden Parent-Draft-Pull-Request. Alle Checkout-Schritte verwenden
`submodules: false`; Framework-/MRTS-Quellen und Gitlinks liegen außerhalb des
Scopes dieses Workflows.



Die eingecheckte `ci/tooling/security-tools.lock.yml` bleibt die einzige
Lockdatei und Source of Truth. Ihre On-Disk-`pinned_actions`-Einträge verwenden
`commit_sha` und `upstream`; Tool-Einträge verwenden `release_commit`, `url`
und `upstream`. Der Updater adaptiert diese Felder nur im Speicher, sodass
bestehende Connector-Consumer kein paralleles Lock-Schema benötigen.

| Action | Version | Unveränderlicher Commit |
| --- | --- | --- |
| `SonarSource/sonarqube-scan-action` | `v8.5.1` | `70bad232163b09d998ea0707ee80c0ec80798c16` |
| `actions/checkout` | `v7.0.1` | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/create-github-app-token` | `v3.4.0` | `f418cff399f7aef4c2f0ad47e25ca7a6abbdd6fc` |
| `actions/download-artifact` | `v8.0.2` | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| `actions/github-script` | `v9.0.0` | `3a2844b7e9c422d3c10d287c895573f7108da1b3` |
| `actions/setup-go` | `v7.1.0` | `d8cbb8045d7f43706b9177cceb36c1f91a6644d5` |
| `actions/setup-python` | `v7.1.0` | `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0` |
| `actions/upload-artifact` | `v7.0.2` | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `github/codeql-action` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` |
| `google/osv-scanner-action` | `v2.7.1` | `32d3cd482bdadfb38b186c0ad1b031902d55d932` |
| `ossf/scorecard-action` | `v2.6.0` | `23f22cd43608bae7a1f1fa2603d7314dee9538a5` |

Für die gehostete Ausführung konfigurieren Sie die Repository-Variable
`WORKFLOW_UPDATER_APP_CLIENT_ID` und das Repository-Secret
`WORKFLOW_UPDATER_APP_PRIVATE_KEY`. Keiner der beiden Werte gehört in das
Repository. Die GitHub App muss auf dieses Repository begrenzt sein und darf
nur `Contents: write`, `Pull requests: write` und `Workflows: write` erhalten.

Der normale CI-Sicherheitsvertrag prüft, dass jeder eingecheckte Workflow durch
die explizite Publisher-Allowlist und die Staging-Liste abgedeckt ist. Ein neuer
Workflow erfordert die Aktualisierung beider Listen. Die Proposed-Tree-Prüfung
kopiert die vollständigen registrierten Vertragseingaben einschließlich ihrer
Offline-Test-Fixtures; diese read-only-Eingaben erweitern die erlaubten
Änderungen des Publishers nicht.

Vor Veröffentlichung führt der private Proposed Tree die inventarisierten Updater-Kontrollen
über `make check-ci-security-contract` aus, einschließlich Release-Auswahl und
negativer Provenance-Kontrollen; CodeQL-Fixtures nutzen Versionen unabhängig
vom aktuellen Lock, und der Integrationstest des kopierten Baums bleibt zur
Rekursionsvermeidung getrennt. Der Validator lädt SHA-256-geprüftes `actionlint`
und `zizmor` aus dem vorgeschlagenen Lock und prüft die vorgeschlagenen Workflows:
Sichere Fixtures müssen `0` liefern,
beide unsicheren Fixtures hoher Severity `14`; Prüfsummenfehler, Tool-Fehler,
unerwartete Exits und Timeouts weisen Kandidaten vor Push oder PR-Erstellung ab.


## Abgeleitete Wartungsmetadaten und offene Voraussetzungen

Wartung darf genau zwei Begleitdateien ableiten: `config/testing/active-cases.json` (nur vorhandene SHA-Felder) und `reports/testing/test-selection-archive.generated.json` (nur `inventory_sha256`). Selektoren, Fälle, Profile, Quellpfade und Subtestmetadaten dürfen sich dadurch nicht ändern. Rekonstruktion aus vertrauenswürdiger Basis muss vor Staging, Veröffentlichung oder Wiederverwendung exakte Bytes und regulären Stage-0-Modus `100644` reproduzieren. Die primäre Allowlist des Actions-Publishers bleibt unverändert. Drei fokussierte Regressionen bestehen jetzt: Ein zukünftiges Go-Minor 1.28 ist zulässig, Rollback erhält fremde Änderungen einer Begleitdatei und stellt eigene Begleitdateien größer als 4 KiB wieder her.

Vier `go.mod`-Deklarationen sowie `requirements-ci.lock`, `requirements-ci-build.lock`, `requirements-dev.txt` sind sieben nicht ausführbare Abhängigkeitsdeklarationen, keine Collector-Quellbindungen. Go-Modul-/Sum-Dateien und die drei Requirements bleiben durch tatsächliche Build-Identität und Quell-Snapshots vor/nach dem Lauf gebunden. Dies vermeidet Metadaten-Churn durch Dependency-Updates, ohne Controller- oder ausführbare Codebindungen zu entfernen.

## Rust-Analyse und Kompatibilität zum aufgezeichneten Framework

[Der Rust-Sonar-Workflow](../../.github/workflows/sonarqube.yml) analysiert die
exakte Event-SHA bei Pushes auf `master` und `rust` sowie Pull Requests desselben
Repositorys; manuelle Läufe sind auf diese Branches beschränkt. Seine einzige
GitHub-Berechtigung ist `contents: read`. Nur der unveränderlich gepinnte
offizielle Scan-Schritt erhält `SONAR_TOKEN`. Die geprüfte Action ist
`SonarSource/sonarqube-scan-action` `v8.5.1` mit Pin
`70bad232163b09d998ea0707ee80c0ec80798c16`, Scanner `8.5.0.16571` und aktiver
Signaturprüfung. Die feste Bindung lautet Projekt
`Easton97-Jens_ModSecurity-conector`, Organisation `easton97-jens` und
`https://sonarcloud.io`. Der Job ist auf 20 Minuten begrenzt und wartet bis zu
600 Sekunden auf das abschließende Quality Gate. Scanner- und Gate-Fehler
bleiben Fehler.

[Die Properties-Datei](../../sonar-project.properties) erfasst Rust-Quellen in
`modsecurity-core`, `modsecurity-rs` und `modsecurity-connectors` sowie Tests in
`tests`. Die Inline-Prüfung weist abweichende Projektbindungen, doppelte oder
mehrdeutige Properties und jede versionierte Rust-Datei außerhalb dieses Scopes
zurück. Dieser Workflow führt keinen Cargo- oder nativen Build aus und erzeugt
keinen Clippy- oder Coverage-Bericht. Striktes Clippy bleibt Teil von
`test-rust`; weder Report-Import noch Coverage-Ausschluss werden erfunden.
Framework und MRTS behalten ihre unabhängige Ownership. Sonar-spezifische
Ausführung bleibt im Workflow-YAML mit dieser Properties-Datei; ein lokaler
Sonar-Scan ist keine Voraussetzung für Repository-Lesezugriffe oder Entwicklung.
Gewöhnlicher Umgang mit Zugangsdaten und das serverseitige Quality Gate gelten
weiterhin.

[Der Vertrag zum aufgezeichneten Framework](../../.github/workflows/test-rust-framework-contract.yml)
läuft bei `rust`-Pushes und Pull Requests mit `contents: read` und einer Grenze
von 15 Minuten. Er lädt nur den vollständigen offiziellen Framework-Commit aus
dem Gitlink des ausgewählten Parent, prüft dessen Git-Objekte und verlangt eine
Standardzulassung `rust-product-v1` mit identischer aufgezeichneter und gewählter
Revision. Er prüft die beiden ursprünglichen Common-Quell-IDs und wiederholt die
Quellzulassung. Sein privater Beleg benennt `source-and-catalog` als Nachweisebene
und `executed_case_count=0`: Kein Common-Fall, Cargo, SDK oder MRTS-Checkout wird
ausgeführt. Es gibt weder Entwicklungs-Override noch Revisions-Pin-Update.
Der geerbte Pin `42f34b33aeec5751ebc6829edf23996f11f3d23f` besitzt diese Rust-API
noch nicht und blockiert daher diesen Workflow, bis die Abhängigkeit über den
getrennten Submodul-Update-Prozess eintrifft. Ein erfolgreicher
Entwicklungsverbund kann diesen Nachweis nicht ersetzen.

Der bestehende OSV-Vergleich, der Gitleaks-Bereichsscan und die CodeQL-Jobs für
Actions/Rust erfassen ebenfalls Pull Requests mit Ziel `rust` und `master`;
Scanner-Verhalten und Redaktion bleiben unverändert. Beide neuen Workflows
sind in der exakten Pfad-Allowlist des Workflow-Tool-Publishers registriert;
die Sonar-Action ist an den zentralen Lock gebunden. Andere vorhandene Pins
werden dadurch nicht erneut validiert. Cloud-Tarif, Main-Branch-Einstellungen
und tatsächliche Verfügbarkeit der PR-Analyse wurden nicht geprüft.
Quellprüfungen und Lint belegen weder eine erfolgreiche gehostete Analyse noch
ein Quality Gate für den aktuellen Head.

## Zentrale gewöhnliche Revisions- und Toolchain-Pins

`ci/tooling/project-versions.lock.json` ist die einzige gepflegte Parent-
Konfiguration für gewöhnliche Framework-/MRTS-Revisionen und Python-/Go-
Toolchains. Ihre generierten Setup-Action-Ansichten bleiben `.python-version`
und `.go-version`. Gewöhnliche Revisionsconsumer prüfen den exakten Parent-
Lock-Blob, unabhängig aufgezeichnete Gitlinks und materialisierte Repository-
HEADs bei deaktivierten Git-Replacements. Komponenten bleiben in der
`ci/lib/common.sh` des ausgewählten Frameworks definiert; Action-/Sicherheits-
Tool-Pins behalten ihre getrennte Lockdatei. Geschützte Broker-Tupel bleiben
unabhängig geprüft. [Projekt-Versionspins](../reference/version-pins.de.md)
erläutern Zuständigkeit, Synchronisierung und Fehlersemantik.

Eine unabhängig geprüfte MRTS-Änderung benötigt einen expliziten Kind-Pin-Handoff.
Der Komponentensynchronisierer akzeptiert `--mrts-sha` nur zusammen mit
`--framework-sha`: Der MRTS-Gitlink des bisher gelockten Framework-Objekts muss
zum alten Lock passen, der Gitlink des Kandidatenobjekts zur separat freigegebenen
MRTS-Identität, bevor die bestehende Transaktion beide gewöhnlichen Revisionsfelder
aktualisiert. Ebenso verlangt `--expected-candidate-mrts-sha` des Kandidatenprüfers
`--candidate-framework-root`. Ohne explizite Freigabe verlangt der Prüfer weiterhin
die gelockte MRTS-Identität; keine automatische Kind-Pin-Freigabe wird abgeleitet.
Ungültige Eingaben, fehlende Objekte und Abweichungen scheitern vor Veröffentlichung.
Diese Optionen begründen keine Remote-Mergeautorität und ändern keine geschützten
Broker-, Composite-, Komponenten- oder Toolchain-Identitäten.

## Framework-Submodul-Wartung und Artefaktbereinigung

`update-submodules.yml` unterscheidet offene Wartungsbranches von Branches, die
nach einem geprüften Merge übrig bleiben. Ein offener Branch muss weiterhin
genau einen vertragskonformen Updater-Commit enthalten. Ein verbleibender
gemergter Branch darf geprüfte menschliche Reparatur-Commits enthalten, wenn
ein Same-Repository-PR mit exakt diesem Head, App-Autor, festem Titel und Marker
gemergt wurde und sein Merge-Commit vom aktuellen `origin/master` erreichbar
ist. Nicht gemergte, fremde, mehrdeutige oder veraltete Identitäten bleiben
Fehler. Die Veröffentlichung baut weiterhin vom aktuellen `master` neu auf,
validiert den Kandidaten, prüft Branch-Races und erstellt einen Draft PR ohne
automatischen Merge.

Die zeitgesteuerte Action in `cleanup-artifacts.yml` wiederholt vorübergehende
GitHub-API-Fehler bis zu dreimal mit dem begrenzten Backoff der gepinnten Action.
Dauerhafte Berechtigungsfehler und nach den Wiederholungen verbleibende
Löschfehler lassen den Job weiterhin scheitern; Aufbewahrungsregeln und
Job-Berechtigungen bleiben gleich.

## Zulassung von Runtime-Pfaden

Envoy- und Traefik-Kompatibilitäts-Stages erzeugen Invocation-eigene Unix-Sockets
über `ci/runtime/lifecycle/with-private-sockets.py` in einem kurzen privaten
Verzeichnis. Evidence- und Build-Artefakte behalten ihre an Revisionen gebundenen
Pfade. Die CLI wählt ausschließlich feste Envoy-/Traefik-Lifecycle-Einstiegspunkte
und deren geprüfte Stage-Argumente. Der Shell-Aufrufer übergibt den aus
`RUNNER_TEMP`/`TMPDIR` ausgewählten Socket-Elternpfad ausdrücklich; der Wrapper
prüft Eigentümer, sichere Vorfahren, den Modus `0700` des privaten Verzeichnisses
und die Unix-Socket-Pfadgrenze von 108 Bytes vor dem Start der ausgewählten Stage. Beliebige Befehlsausführung
ist nicht über die CLI verfügbar. Der Wrapper prüft den temporären Elternpfad, leitet Beendigungssignale
weiter, weist verbliebene laufende Prozesse zurück und prüft das Prozessende,
bevor er Socket-Dateien löscht. Das Verzeichnis bleibt erhalten, wenn sicheres
Prozessende oder sichere Bereinigung nicht feststeht. Direkte Harness-Aufrufe mit kurzen Pfaden
behalten ihr privates Fallback-Verzeichnis. Der Traefik-Runner lässt den exakten
vorbereiteten Pfad `BUILD_ROOT/traefik-connector/bin/traefik` mit denselben
Eigentümer-, Modus-, Vorfahren- und Symlink-Prüfungen wie bei gecachten Binaries
zu; andere Executables im Build-Baum bleiben unzulässig.

## Zulassung des Traefik-Response-Observer-Loaders

Der feste eingecheckte `modsecurityResponseObserver` verwendet Linux
`SO_PEERCRED`, um den Response-Companion-Peer zu authentifizieren. Yaegi muss
für diese Prüfung den eingeschränkten `syscall`-Import bereitstellen. Die
`.traefik.yml` des Observers deklariert `useUnsafe: true`; die
Betreiberkonfiguration aktiviert dies ausschließlich für dieses lokale Plugin
über `experimental.localPlugins.modsecurityResponseObserver.settings.useUnsafe`.
Beide Deklarationen sind erforderlich. Das statische Beispiel und beide
Smoke-Einstiegspunkte aktivieren außerdem `experimental.abortOnPluginFailure`,
damit ein Observer-Ladefehler den Start abbricht, statt seine Route unverfügbar
zu lassen. Passende ältere Build-Constraints
`// +build linux` / `// +build !linux` ergänzen die modernen
`//go:build`-Constraints, damit Yaegi unter Linux die Linux-Credential-
Implementierung auswählt und anderswo den fehlgeschlossenen Stub erhält.

Diese Aktivierung gilt nur für die feste Repository-eigene Observer-Quelle,
die ohne Symlinks im privaten Smoke-Arbeitsverzeichnis bereitgestellt wird.
Sie ist keine globale Aktivierung oder Erlaubnis zum Laden anderer Plugins.
Die bestehende Peer-UID-/GID-Authentifizierung und private Socket-Zulassung
bleiben erforderlich; das Abschalten von `SO_PEERCRED` zur Vermeidung eines
Interpreter-Importfehlers würde diese Authentifizierungsgrenze entfernen.

## Wiederherstellung gepinnter Apache-HTTPD-Quellen

Die Parent-Runtime-Bereitstellung aktiviert eine eng begrenzte Wiederherstellung
für gepinnte HTTPD-Quellarchive: Nur eine direkte `404`-Antwort der exakten
kanonischen URL `https://downloads.apache.org/httpd/httpd-<version>.tar.bz2`
erlaubt einen Abruf unter `https://archive.apache.org/dist/httpd/` mit demselben
Dateinamen. Version und konfigurierter literaler SHA-256 bleiben unverändert.
Redirects, Berechtigungsfehler, Zeitüberschreitungen, fremde Hosts und andere
Komponenten lösen diese Wiederherstellung nicht aus. Der Digest wird vor
Archivauflistung oder Extraktion geprüft. Die Cache-Identität bleibt an das
kanonische Quelltupel gebunden; Metadaten erfassen die tatsächliche Download-URL
und den ausdrücklichen Wiederherstellungsgrund.

## Geprüfter CI-Abhängigkeitsbuild für Python 3.15

Die Python-`3.15.2`-Lane verwendet den geprüften PyYAML-`6.0.3`-Quellbuildvertrag.
Die ausdrücklich geprüfte Ausnahme in
`ci/tools/install-ci-dependencies.py` verwendet ausschließlich die offizielle
SHA-256-gepinnte Quelldistribution dieses Releases und die exakten offiziellen
universellen Build-Tool-Wheels aus `requirements-ci-build.lock`. Sie erstellt
einen eigenen externen Builder, deaktiviert LibYAML, weist native Erweiterungen
sowie unerwartete Wheel-Metadaten/Abhängigkeiten zurück und installiert das
entstandene reine Python-Wheel über seinen berechneten Hash. Andere Sourcebuilds,
offene Abhängigkeitsauflösung und Downloads durch Build-Isolation sind nicht erlaubt.
Der Backend-Prozess erhält eine von Zugangsdaten bereinigte Umgebung und eine
Offline-Abhängigkeitsauflösung; dies belegt keine Netzwerkisolation durch das Betriebssystem.

Die Workspace-Zulassung erfolgt vor Downloads. Verwenden Sie `RUNNER_TEMP` oder
explizit `--build-root`; `TMPDIR` ist kein impliziter Fallback. Die gewählte
Wurzel muss dem Aufrufer gehören und Gruppen-/Fremdschreibrechte ausschließen.
Ihre vollständige Ahnenkette muss aus echten Verzeichnissen von root oder dem
Aufrufer bestehen; nur root-eigene Sticky-Vorfahren dürfen öffentlich schreibbar
sein. Symlinks und Parent-Traversal werden abgelehnt. Der Installer verwendet
den zugelassenen kanonischen Pfad und erzeugt ein privates Arbeitsverzeichnis.
Dies verhindert, dass ein anderer Benutzer Pfade zwischen Hashprüfung und
Backend-Ausführung ersetzt; normale private Allokation unter einem geschützten
Sticky-Verzeichnis war für sich kein Exploitnachweis.

Lokale Nutzung verlangt ein aufgabeneigenes Virtual Environment. Hosted-Workflows
übergeben `--ci-toolcache` nur für den gewählten `actions/setup-python`-Interpreter;
der Python-Candidate-Validator übergibt zusätzlich seine unabhängig geprüfte
`--expected-version`. Standard bleibt die kanonische `.python-version`.
Parent-Jobs mit bestehender Framework-Lockdatei übergeben
`--framework-lock modules/ModSecurity-test-Framework/requirements-ci.lock`;
dies weist Abhängigkeits-/Versionsdrift zurück und erhält PyYAML `6.0.3`, während
der Parent das geprüfte Python-3.15-Artefakt verantwortet. Die Abhängigkeitsvorbereitung
selbst verändert keine Repositories oder Gitlinks; dies ist keine Framework-Runtime-Qualifizierung.

Für die schreibgeschützte Submodul-Validierung ruft der normale Runner den
geprüften Installer im geschützten Modus `--ci-toolcache` auf, solange der
Framework-Checkout noch dem gepinnten Parent-Gitlink entspricht: vor dem
Kandidaten-Checkout und der ersten YAML-abhängigen Kandidatenvertragsprüfung.
Installer-Code und Framework-Lock stammen aus diesem gepinnten Checkout;
bei der Vorbereitung läuft kein Kandidatencode.
Die Runtime mit der geprüften reinen Python-Abhängigkeit wird anschließend
schreibgeschützt eingebunden. Nach dem Privilegienwechsel prüft der Kandidat
die Abhängigkeit durch einen isolierten `-I`-Import und führt danach
`quick-check` mit dem ursprünglich gewählten Interpreter aus. Innerhalb von
`/external` werden keine Abhängigkeiten oder Builder-Ausgaben hinzugefügt;
dessen Rechte- und Symlink-Schutz bleiben unverändert.

Die Python-, Go-, Workflow-Tool- und Submodul-Updater rufen den Interpreter-Verifier mit
`python3 -P` und dem exakten Pfad des ausgewählten Interpreters auf. Das
entspricht dem Verifier-Befehlsvertrag des gepinnten Frameworks und schließt
das Skriptverzeichnis aus Pythons implizitem Importpfad aus. Native Jobs authentifizieren Framework-Gitlink und initialisierten Checkout
durch eine reine Shell-Prüfung vor Setup und dem stdlib-Interpreter-Verifier;
die Kontextbindung erfolgt danach vor anderen Python-Verbrauchern. Bei Jobs mit der unveränderlichen Kontext-Action müssen vor ausgechecktem
Python sowohl committed Gitlink als auch initialisierter Checkout zum
ausgewählten SHA dieser Action passen. Der Komponenten-Synchronisierer
projiziert diese sechs Prüfungs-Pins durch ein geschlossenes Datei-/Anzahlregister
gemeinsam mit den bestehenden Action-/Input-Pins und verwirft veraltete, fehlende
oder zusätzliche Prüfungs-Pins. Auch der
Submodul-Resolver richtet Python jetzt ein und prüft es. Der Go-Resolver auf
Trusted-Base behält seinen separat geprüften Kompatibilitäts-Bootstrap.

Die gemeinsam autorisierte Integration pinnt Framework auf
`a26b028104b28ddd980290b5af7b3fb195c43f9a`, einschließlich Python-3.15-Updater
und passender Framework-Inventare/Composite-Reihenfolgen. Der native
Komponenten-Synchronisierer aktualisiert Projekt-Lock und 22 registrierte
Workflow-Projektionen einschließlich der sechs frühen Prüfungs-Pins zusammen
mit dem Parent-Framework-Gitlink. Der native Python-Vertrag akzeptiert jetzt
53 Jobs; der exakte Framework-Kandidatenvertrag besteht mit NGINX
`release-1.31.6`. Frameworks Kind-Gitlink `tools/MRTS` und der Parent-MRTS-Lock
bleiben bei `8a6bb546c4c81d8ffc7be801dceac60c6925685f`; MRTS-Quelländerungen
sind nicht enthalten. Dies sind lokale Ergebnisse des gemeinsamen Checkouts
und der Verträge; gehostete Ausführung und erfolgreicher Parent-PR sind noch
nicht belegt.

Der gemeinsame Stand nutzt außerdem Frameworks geprüften Ruff-`0.17.3`-Lock
sowie die Upstream-Korrekturen für Maintenance-Imports, Diagnostik und Tooling.
Die Canonical-Maintenance-Transaktion lässt die eine registrierte Ausgabe
`.github/workflows/ci-findings-regressions.yml` zu; das Replay des archivierten
43-Update-Plans prüft diese Pfadkorrektur ohne Veröffentlichung jener
Komponentenupdates. Jener Wartungsnachweis verwendete Python `3.15.1` und NGINX
`release-1.31.6`; er belegt keine aktuellen Komponentenversionen. Diese
Readiness-Änderung wählt Python `3.15.2`. Aktuelle Laufzeittupel bleiben im
exakten ausgewählten Framework verankert; die MRTS-Auswahl bleibt getrennt.

## Eingeschränkter Python-3.15-Patch-Updater

`.github/workflows/update-python-version.yml` hat genau vier Jobs:
`resolve-python-patch`, `validate-python-patch`, `publish-python-update` und
`report-python-update-outcome`. Er wird ausschließlich durch den Montags-
Zeitplan `17 6 * * 1` oder `workflow_dispatch` ausgelöst, serialisiert pro
Repository über
`modsecurity-conector-python-version-maintenance-${{ github.repository }}`
ohne einen laufenden Wartungsversuch abzubrechen und lässt Arbeit nur für die
kanonische Nicht-Fork-Ref `master` von `Easton97-Jens/ModSecurity-conector` zu.

Der Resolver verwendet den exakten vertrauenswürdigen Event-SHA, die kanonische
Projekt-Lockdatei samt geprüfter `.python-version`-Ansicht und `scripts/update-python-version.py --check --json`, um
die typisierten Outputs `status`, `current_version`, `latest_version` und
`update_available` auszugeben. Vor der Ausgabe lädt er ausschließlich den
festen Helper `ci/tools/python_runner_builds.py` aus diesem gepinnten
vertrauenswürdigen Framework-Checkout. Der Helper ruft das begrenzte offizielle
`actions/python-versions`-Manifest ohne Credentials oder Redirects ab und
verlangt dieselbe stabile CPython-Version und das exakte Archiv für
`ubuntu-26.04`/`x64`. Fehlende oder ungültige Manifest-/Build-Metadaten führen
vor Candidate-Setup oder Veröffentlichung zum Fehler; eine veröffentlichte
Version allein belegt keine Runner-Verfügbarkeit. Die Prüfung lädt keinen
Candidate-Code; der CLI-/JSON-Vertrag des Updaters bleibt unverändert.
Der Validator installiert und prüft den
Candidate-Patch unabhängig, löst ihn mit `--expected-version` erneut auf,
nutzt hash-gesperrte CI-Abhängigkeiten und führt vor der Veröffentlichung die
Python-/Versions- und CI-Sicherheitsverträge aus. Beide Jobs besitzen nur
`contents: read`.

Das normale `GITHUB_TOKEN` bleibt im Publisher bei `contents: read`. Nur dieser
Job liest die App-Konfiguration, erstellt das vorhandene SHA-gepinnte
GitHub-App-Token und begrenzt dieses Token auf `Contents: write` und
`Pull requests: write`. Er fordert nie Schreibrechte für `Workflows`,
`Actions` oder `Issues`; das weitergehende oben genannte `Workflows: write`
gehört nur zum getrennten Workflow-/Tool-Updater. Der Publisher besitzt keinen
Schreibpfad über `github.token`.

Der Publisher übergibt den Step-Output `changed` vor der Shell-Ausführung über
eine benannte Umgebungsvariable und akzeptiert nur den literalen Wert `true`.
Er interpoliert keine GitHub-Actions-Ausdrücke direkt in einen Shell-Befehl;
dadurch bleibt die Output-Prüfung fehlgeschlossen und vermeidet
Workflow-Template-Injection.

Vor einem Schreibzugriff verlangt der Publisher entweder keinen Wartungs-Branch
und keinen passenden PR oder genau einen Same-Repository-Draft-PR mit festem
Titel und Marker `<!-- modsecurity-conector-python-315-updater -->`, Basis
`master` und deaktiviertem automatischen Merge. Er prüft bei einem bestehenden
Branch dessen historischen Scope, baut danach von aktuellem vertrauenswürdigem
`origin/master` neu auf, ändert nur das Lock-Feld `python_version` samt
`.python-version`-Ansicht, staged nur diese beiden Dateien
und verwendet beim sicheren Ersetzen des verifizierten Wartungs-Branch nur die
exakte Form
`--force-with-lease=refs/heads/$UPDATE_BRANCH:$EXPECTED_REMOTE_TIP`. Ein
unbedingter Force-Push, ein Default-Branch-Update, Merge oder Auto-Merge ist
nicht erlaubt.

Der resultierende Same-Repository-Draft-PR dokumentiert vorherige/vorgeschlagene
Version, Python.org-Metadaten-URL, Validierungs-Run-URL, Framework-Referenz-SHA
und die Pflicht zu manueller Prüfung/manuellem Merge auf Englisch und Deutsch.
Der `report-python-update-outcome`-Job mit leeren Berechtigungen läuft immer
und weist inkonsistente Resolver-, Validator- oder Publisher-Zustände zurück;
bei einem aktuellen Resultat berichtet er, dass kein Branch, Commit oder PR
geändert wurde.

## Workflow-Linting

Das wiederverwendbare Fünf-Connector-Profil prüft seinen No-CRS-Workflow-Vertrag
vor der Matrixauflösung und verlangt Workflow-weites `permissions: {}` samt
nur den festen Job-Lesegrants. Dies erkennt Berechtigungs-/Wiring-Drift früh.

`ci-security-workflow-lint.yml` führt checksum-verifiziertes `actionlint` aus
und übergibt den `ShellCheck`-Pfad des Runners, wenn er verfügbar ist. Zudem
läuft checksum-verifiziertes `zizmor` offline gegen alle Workflow-Dateien. Eine
absichtlich unsichere Fixture muss fehlschlagen und eine sichere Fixture muss
bestehen; beide Fixtures sind keine ausführbare Produktkonfiguration.

GitHubs Repository-eigene `$/`-Referenzen wählen die laufende Revision. Da das
gepinnte `actionlint` `v1.7.12` sie nicht unterstützt, übersetzt
`ci/tools/lint_workflows.py` nur sichere
literale `uses`-Pfade an YAML-Token-Positionen im Speicher in gleich lange
`./`-Texte für den actionlint-stdin. Quellen, Skripte, Kommentare und
Runtime-Referenzen bleiben erhalten; `zizmor` prüft die Originale. Siehe die
[GitHub-Syntax-Ankündigung](https://github.blog/changelog/2026-07-30-reference-same-repository-actions-with-self-repository-syntax/)
und das [actionlint-Kompatibilitäts-Issue](https://github.com/rhysd/actionlint/issues/711).

Beide Adapter akzeptieren keine Tool- oder Workflow-Pfadargumente und ermitteln
nur Repository-YAML-Workflows samt zwei festen Berechtigungs-Fixtures.
Security-CI nutzt `RUNNER_TEMP/security-tools/actionlint`; boolesches
`--candidate-tree` nutzt das feste heruntergeladene Tool des privaten Proposed
Trees. Sie weist Traversal, Symlink-Vorfahren, fremdes/beschreibbares Tool-Staging
und nichtreguläre Dateien zurück, nutzt bei Verfügbarkeit `/usr/bin/shellcheck`
und behält die Integrität durch den Prüfsummen-Fetcher.
Lokales `make lint` nutzt dagegen optional installiertes `actionlint` aus `PATH`
über `ci.tools.lint_installed_workflows`, mit derselben Normalisierung im Speicher,
unveränderten Quellen, ShellChecks Standard-Pfadsuche, ohne Downloads sowie mit
erhaltenen Fehler- und Timeout-Ergebnissen.

Gehostetes NGINX reserviert vor Provisionierung einen Invocation-eigenen
Runtime-Snapshot, übergibt seinen exakten Pfad mit
`SKIP_RUNTIME_COMPONENT_PREPARE=1` durch `env -i` und prüft Ziel und Cache vor
dem Harness. CI-Übergaberegressionen prüfen zurückgewiesene Metadaten und
gescheiterte Provisionierung, um unbemerkten erneuten Aufbau zu verhindern.

## Secret- und Dependency-Scanning

Für einen Pull Request berechnet Gitleaks `git merge-base` aus den exakten
Base- und Head-SHAs, scannt nur diesen Commit-Bereich und aktiviert Redaction.
Zeitgesteuertes und manuell ausgelöstes Full-History-Gitleaks-Scanning ist
advisory, bis historische Findings triagiert sind; es darf andere Arbeit nicht
stillschweigend blockieren.

OSV scannt den exakten Pull-Request-Base-SHA und den exakten
Pull-Request-Head-SHA, vergleicht die Resultate und meldet neu eingeführte
Findings. Es führt weder automatische Dependency-Updates noch automatische
Dependency-Remediation aus. Der zeitgesteuerte Scan ist ebenfalls advisory,
damit ein repositoryweites historisches Dependency-Finding triagiert werden
kann, bevor es zur blockierenden Regel wird.

## CodeQL- und Scorecard-Grenzen

Das aktuelle `ci-security-codeql.yml` enthält getrennte Analysejobs für
Actions und Rust mit `build-mode: none`. Pull Requests mit Ziel `master` oder
`rust` sind enthalten; Pushes, Zeitplan und manuelle Läufe behalten ihre
bisherige Auswahl. Jeder Job gewährt nur `contents: read` und die
Code-Scanning-Berechtigung `security-events: write`. Dieser Workflow baut
kein natives SDK, führt die früheren Go-/C-Jobs nicht aus und belegt keine
Connector-/Runtimequalifikation.

Scorecard nutzt Read-only-Berechtigungen für Same-Repository-Pull-Requests und
checkt den exakten Pull-Request-Head aus. Fork-Pull-Requests analysiert dieser
Job absichtlich nicht, weil ihr Head kein vertrauenswürdiger
Same-Repository-Ref ist. Die Default-Branch-Scorecard lädt SARIF nur mit der
separaten Berechtigung `security-events: write` hoch.

## Report-Scope des sequenziellen Smokes

`test-full-smoke-sequential.yml` verwendet die dedizierten Ziele
`test-smoke-sequential-no-crs` / `test-smoke-sequential-with-crs`.
Sein nativer Producer liefert Apache-/NGINX-Smoke-Ergebnisse, nicht die Full-
Matrix-, MRTS- und weiteren Runtime-Eingaben der allgemeinen Report-Aktualisierung.
Das Profil `bounded-smoke` entspricht diesem tatsächlichen Producer-Scope;
das Verhalten von allgemeinem `test-no-crs`, `test-with-crs` und
`refresh-all-reports` (`--strict-inputs`) bleibt unverändert.

Das begrenzte Profil verlangt frische Coverage- und Runtime-Cache-Reports aus
demselben Run. Ein privater Beleg bindet den exakten Parent-Commit, verifizierte
Framework-/MRTS-Gitlinks und Checkouts, festen Framework-Pfad, Variante, Build-
Root und native Fallauswahl. Jede ausgewählte Apache-/NGINX-Zeile muss richtige
Variante und Connector ausweisen, live ausgeführt sein und bestehen; fehlende
oder zusätzliche Fälle sind unzulässig. Die Produktions-CLI lässt nur ihre festen Parent-/Framework-Roots zu; native
Fallermittlung ist zeitlich begrenzt und leert geerbte Scope-Steuerungen.
Fehlgeschlagener/blockierter Producer-Status, veraltete oder symlinkbasierte
Eingaben, Identitätsdrift und beibehaltene Ausgaben lassen die Validierung scheitern. Der Snapshot-Generator muss frische
Parent-eigene Ausgabe für diesen Run schreiben, bevor beide verpflichtenden
Reports erfolgreich sind. Generierte Ausgabe ist Runtime-Evidence und keine
gestagte Quelländerung. Dieses Smoke-Profil erhöht keine Full-Matrix-, MRTS-
oder Response-Body-Coverage-Claims.

## Gewöhnlicher NGINX-Funktionskatalog und Host-Inventar

Der sequenzielle Apache-/NGINX-Producer verwendet
`ci/runtime/lifecycle/run-bounded-nginx-cases.py` für den gewöhnlichen NGINX-
Katalog. Er verwendet die bestehende typisierte Functional-A-Runtime je Fall,
mit festem `sudo`-/`env -i`-Einstiegspunkt, exakten Prüfungen committeter
Revisionen/Kataloge/Artefakte, einem getrennten Nicht-Root-NGINX-Worker und
einem Root-eigenen Traversal-Namespace. Builds, Downloads, CRS-Bereitstellung
und native Normalisierung bleiben unprivilegiert. Vor der privilegierten Fall-
Runtime werden vorbereitete CRS-Quelle und Preamble gegen die exakte Framework-
Release-Identität geprüft. Jeder Fall erhält frische Runtime-Pfade; begrenzte
normalisierte Ergebnisrecords werden in einen privaten Runner-eigenen Beleg
projiziert. Die vollständige native Fallmenge muss übereinstimmen, live laufen
und bestehen, bevor eine erfolgreiche Zusammenfassung geschrieben wird. Der
Harness bindet natives `case-info --output-root` ausdrücklich an seinen
validierten privaten Work-Root.

Diese Candidate-eigene Functional-A-Route belegt gewöhnliche funktionale
Ergebnisse. Sie aktiviert den unveränderlichen geschützten Broker nicht und
liefert keine adversariale Broker-Attestierung.
`make check-bounded-smoke-runtime-contract` führt die zuständigen Runtime-
Testmodule in diesem initialisierten Framework-Kontext aus. Die CI-Sicherheits-
Baseline des kopierten Updater-Baums bleibt getrennt und materialisiert weder
Framework-Quellen noch Git-Metadaten.

Beendet sich ein nativer NGINX-Fall vor der Erzeugung eines gültigen Ergebnisses,
erhält der Coordinator seinen tatsächlichen Exit-Code und projiziert Diagnose-
JSON in den vorhandenen privaten Runner-Beleg. Er liest nur das feste Root-
eigene, einfach verlinkte reguläre Harness-Log des Falls mit Modus `0600` über
einen No-Follow-Descriptor, mit einer Grenze von 131072 Bytes und stabiler
Dateiidentität. Der begrenzte Auszug ist JSON-escaped und enthält den Digest
des vollständigen Logs sowie die aktuelle Revisions-/Fall-/Variantenidentität.
Diese Diagnose ist kein normalisiertes Ergebnis und belegt keinen Fall-Pass.

Der Apache-Prozessguard durchquert Vorfahren mit ausschließlich Ausführungsrecht
über `O_PATH|O_DIRECTORY|O_NOFOLLOW` und erhält `O_RDONLY` für den privaten Leaf.
Descriptor-relative Eigentümer-, Modus-, Identitäts- und Symlink-Prüfungen bleiben
verbindlich; der gemeinsame Root-Namespace bleibt `0711` und der Runner-Workspace
bleibt `0700`.

Das generische Traefik-No-CRS-Host-Inventar löst ausschließlich das exakt
bereitgestellte Binary unter dem aktuellen Connector-Build-Root über
`ci/runtime/lifecycle/resolve-traefik-host-binary.py` auf. Eigentümer-, Dateityp-,
Link-, Schreibmodus-, Ausführbarkeits- und Containment-Prüfungen weisen ein
unsicheres Staging zurück. Geerbtes `TRAEFIK_BIN` und Shared-Cache-Pfade können
diesen Host nicht ersetzen; fehlendes/unsicheres Staging belässt das Inventar
bei `not_provisioned` und umgeht das Gate für konkrete Versions-Evidence nicht.
Das native Full-Lifecycle-Profil behält seinen getrennten Vertrag zur
Binary-Auswahl.

Das Apache-Host-Inventar verlangt einen erfolgreichen nativen Versionsbefehl
und genau eine gültige `Server version: Apache/`-Zeile aus stdout mit ASCII-
Versionsziffern. Stderr-Warnungen bleiben auf stderr sichtbar und werden nicht
zur Hostversion. Leere, reine Warnungs-, doppelte und gemischte Produktfamilien-
Ausgaben werden abgelehnt; weder Warnungen noch fehlgeschlagene Befehle belegen
eine konkrete Version.

Legacy-Ziele der offenen Connectoren verwenden einen festen Parent-Launcher,
um die exakt zentral vorbereiteten Envoy-, Traefik- und Lighttpd-Binaries an
die bestehenden Framework-Einstiegspunkte zu übergeben. Er weist geerbte Binary-
Overrides und unsichere Stage-Dateien zurück. Envoy-Service und Response-Observer
sind an den aktuellen gemeinsamen Buildroot gebunden; fehlende Binaries bieten
keinen Fallback auf ältere Services. Die native Start-Wiring-Prüfung führt
Legacy-Übergabe und Adapter tatsächlicher Ergebnisse über ausgeführte Prozess-
Fixtures in der gewöhnlichen Connector-CI aus.

Die Envoy-Kompatibilitätsbrücke erhält den gebauten nativen `ext_authz`-Pfad.
Vor dem bestehenden Legacy-Ergebnisformat verlangt sie frische private Client-
Beobachtungen ohne Payload für HTTP 200/403, ein passendes Request-Header-Deny-
Ereignis mit Regel `1000001` und Transaktion `envoy-block-1` sowie bestätigten
Prozessstopp. Runtime- und Targeted-Dateinamen bezeichnen denselben begrenzten
Zwei-Request-Record mit tatsächlichem Libmodsecurity-Backend. Native Fehlercodes
bleiben erhalten, frühere PASS-Ausgaben werden invalidiert. Body-, CRS- und
Katalogauswahl lassen sich durch dieses Paar nicht belegen; kanonische Katalog-
IDs und Coverage werden nicht behauptet.

## Validierung und Einschränkungen

Führen Sie `make check-ci-security-contract` für fokussierte statische Verträge
und die Validierung der Lock-Einträge aus. GitHub Actions-, CodeQL-, OSV-,
Gitleaks- und Scorecard-Ergebnisse sind nur Evidenz für Workflow, Event,
exakten SHA und Berechtigungen. Sie erzeugen keine automatischen Fixes,
ändern keinen Branch-Schutz, umgehen keine Reviews und ersetzen keine
Connector-/Runtime-Tests.
