# Change Record: Statische Connector-Mode-Workflow-Abdeckung

**Sprache:** [English](CR-20260812-connector-mode-workflow-coverage.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20260812-connector-mode-workflow-coverage |
| Datum (UTC) | 2026-08-12, reconciled 2026-12-03 |
| Basis-Revision | `ea3b48abab7940de49997a371f9117b409c05a2a` |
| Delivery-Status | Draft-PR [#279](https://github.com/Easton97-Jens/ModSecurity-conector/pull/279) erhielt den unten dokumentierten Parent-Abgleich. Die aktuellen Hosted-Ergebnisse stehen in den PR-Prüfungen. |

### Abgleich mit master vom 2026-12-03

Der Merge übernimmt Parent-`master` bei `70bec7f0ec53da41ae81e6096a376e7fe4208359`
in den Draft-Branch ab `b901fa2e23685dd4a98e5617c7ed07945b1bf5c9`.
Die 16 Konflikte wurden gemäß der mit Parent #434 eingeführten Framework-
Delegation aufgelöst. Der Parent-Baum verwendet den übernommenen Framework-Pin
`1b8a0905ea503240e471d5acece7e90890d4cfdf`. Die Stock-/Patched-Helper für
Lighttpd sind bereits in master enthalten. Der Report-Index folgt dem
aktuellen Archivvertrag.

- No-CRS/no-MRTS nutzt `all-connectors-no-crs.yml` und sein wiederverwendbares
  Framework-Profil. Der Parent-Aufruf verwendet nun die gültige Syntax
  `./.github/` für das eigene Repository. Zeitplan, manueller Start und
  lesende Job-Berechtigungen bleiben erhalten.
- With-CRS/no-MRTS nutzt die gepinnten Framework-Zellen und die Aggregation
  für exakt fünf Connectoren aus master. Die ausgewählte Block-Evidence
  von Apache und HAProxy lässt den Allow-Kontrollfall entsprechend dem
  aktuellen Profilvertrag unbeobachtet.
- Keines der beiden MRTS-Profile besitzt an dieser Revision eine
  entsprechende gepinnte Framework-CI-Action. Die alten PR-Workflows
  referenzierten entfernte Parent-Tools. Ihre Inhalte, der alte
  Summary-Renderer, Profilindex und die CRS-Cache-Promotion bleiben in der
  PR-Historie bei `b901fa2e` erhalten.

Die verbleibenden Referenzen auf `$/.github/actions/connector-context` in den
gepinnten Framework-Actions benötigen eine Framework-seitige Korrektur.
Der aktuelle Parent-Diff berührt keinen Framework- oder MRTS-Quellcode.
Dieser Abgleich belegt weder einen Lauf der vollständigen Matrix noch
Runtime-Parität für Apache und HAProxy. Die folgenden Abschnitte dokumentieren
die August-Implementierung und ihre historischen Prüfungen einschließlich
der Sonar-Ergebnisse.

Die lokale Prüfung des Abgleichs bestand: `actionlint` für die drei
betroffenen Parent-Workflow-Einstiegspunkte, `ci/tools/new-change-record.py check`,
`make check-bilingual-docs`, `make check-doc-links` und `git diff --check`
gegen den übernommenen Master-Baum. Für die Dokumentationsprüfungen war
der exakte Framework-Pin isoliert ausgecheckt. Ein verschachtelter
MRTS-Checkout war dafür nicht erforderlich.

## Motivation und Problemstellung

Der aktuelle Connector-Zustand benötigt eine explizite, wahrheitsgetreue
Workflow-Oberfläche für die vier CRS/MRTS-Mode-Kombinationen, ohne nicht
implementierte Fähigkeiten zu behaupten. Apache und HAProxy besitzen native
Runtime-Pfade für alle vier Modes. Envoy, Traefik und lighttpd haben einen
No-CRS/No-MRTS-Runtime-Pfad, einen statischen Framework-Contract für
With-CRS/No-MRTS und keinen unterstützten MRTS-Full-Matrix-Route. NGINX ist
bewusst ausgeschlossen, weil sein geschützter Broker eine separate
Trust-Grenze hat.

## Akzeptanzkriterien

- Vier benannte Top-Level-Workflows enthalten jeweils genau eine direkte,
  statische `strategy.matrix.include` mit fünf Zeilen und bilden gemeinsam die
  geforderten zwanzig Cells ohne NGINX- oder `_template`-Zeilen ab.
- Runtime-Cells rufen vorhandene native Controls auf und bewahren Cleanup und
  Exit-Status. Contract-Cells führen den bestehenden statischen Framework-
  Contract aus und behalten seine Unterscheidung
  `CONTRACT_VALIDATED`/`UNATTESTED` bei.
- Expected-unsupported-Cells rufen den realen Full-Matrix-Runner für den
  selektierten Connector, `unknown` und `_template` auf; jeder Aufruf muss mit
  Exit `2`, der Invalid-Choice-Diagnose und ohne Build-Root abweisen.
- Die Workflow-Sicherheit bleibt read-only und fail-closed: immutable
  Action-Pins, keine Secrets oder Write-Tokens, keine persistierten Checkout-
  Credentials, kein `pull_request_target`, kein Cache, keine Privilege-
  Escalation und keine breiten Artifact-Veröffentlichungen.
- Jede Framework-Python-Dependency-Installation in den neuen Workflows
  verwendet `requirements-ci.lock` mit `--require-hashes` und
  `--only-binary=:all:`; keine ruft `make setup-dev`,
  `bootstrap-python.sh`, `requirements-dev.txt` oder ein ungepinntes Pip-
  Upgrade auf.
- Bei einem Pull Request verwenden Checkout und die aufgezeichnete Parent-
  Revision die unveränderliche Event-Head-SHA; `github.sha` ist nur der
  Fallback für manuellen Dispatch.
- Parent- und Framework/MRTS-Gitlinks bleiben bei
  `1260aaae411ecf88cf50dc480b80e2e20ac47901` beziehungsweise
  `615b13bacbd008562c17408246c41ab27dca3104` fest.

## Implementierungsentscheidung und Begründung

Die vier Workflows verwenden genau die fünf Nicht-NGINX-Connectors: `apache`,
`envoy`, `haproxy`, `lighttpd` und `traefik`. Ihr statisches Mapping lautet:

| Connector | no-crs/no-mrts | with-crs/no-mrts | no-crs/with-mrts | with-crs/with-mrts |
| --- | --- | --- | --- | --- |
| apache | runtime | runtime | runtime | runtime |
| haproxy | runtime | runtime | runtime | runtime |
| envoy | runtime | contract | expected_unsupported | expected_unsupported |
| traefik | runtime | contract | expected_unsupported | expected_unsupported |
| lighttpd | runtime | contract | expected_unsupported | expected_unsupported |

Die Implementierung verwendet ausschließlich vorhandene Parent-Entrypoints.
Sie fügt keine Connector-Fähigkeit hinzu, ändert weder die Full-Matrix-
Allowlist noch Framework- oder MRTS-Source und verändert weder den bestehenden
Workflow-Tool-Updater noch seinen Workflow. Dessen nicht zusammenhängende
All-Workflow-Inventurregression scheitert bereits im sauberen Basisstand an
einem action-freien lokalen Reusable-Caller; dieser Task schwächt oder ändert
dieses Testorakel nicht.

Alle vier Pfadfilter enthalten jetzt ihre direkten Interpreter-, Provisioning-,
Provenance-, Report-Helper- und `.gitmodules`-Abhängigkeiten. Der fokussierte
Contract verlangt in jedem Workflow dasselbe geschlossene Trigger-Set; NGINX
bleibt ausgeschlossen.

Die drei Workflows, die `verified-haproxy-case` direkt aufrufen, leiten
`haproxy_source_root="$CACHE_ROOT/shared/sources"` ab, weisen einen Root
außerhalb von `$CACHE_ROOT` zurück und übergeben ihn nur an dieses Make-Target.
Damit entspricht der Aufrufer dem `SOURCE_ROOT`- und `CRS_SOURCE_DIR`-Pfad des
Component-Snapshots; der separate No-CRS/No-MRTS-HAProxy-Pfad und der
Framework-Containment-Guard bleiben unverändert.

Die elf Runtime-Cells und die drei statischen Framework-Contract-Cells
installieren ihre erforderliche Python-Dependency aus der hash-gesperrten
Framework-`requirements-ci.lock`. Jede verwendet `--require-hashes`,
`--only-binary=:all:` und `pip check` statt `make setup-dev`, des Framework-
Development-Bootstraps oder eines veränderlichen Dependency-Pfads. Die
ausgecheckten Parent-, Framework- und MRTS-Revisionen werden vor dem Lesen
dieser Lockdatei gegen die aufgezeichneten immutable SHAs verifiziert. Dies
vermeidet das zuvor identifizierte, in `FND-PARENT-0052` verfolgte
Mutable-Pip-Muster, ohne einen Dependency-Lock oder Framework-Source zu ändern.

With-MRTS-Runtime-Cells verwenden den bestehenden nativen Control
`action_allow_phase1_pass` und weisen ausdrücklich auf DetectionOnly-Semantik
hin; sie behaupten keine Enforcement-Wirkung. Die separaten No-MRTS-Runtime-
Cells behalten `action_deny_phase1`/HTTP `403` als Enforcement-Nachweis. Der
fokussierte No-CRS/With-MRTS-HAProxy-Zweig setzt vor seinem nativen
Case-Target den vorhandenen literalen Selektor
`RUNTIME_COMPONENT_TARGET=haproxy`. Dieser Zweig benötigt kein CRS und kann
deshalb das nicht zugehörige Apache-Archiv vermeiden, ohne seinen realen
HAProxy-Runtime-Pfad zu ändern. Die beiden With-CRS-HAProxy-Zweige behalten
bewusst die vorhandene All-Components-Vorbereitung. Für die
With-CRS/With-MRTS-Cells von Apache und HAProxy wird der frische CRS-Checkout
zunächst unterhalb des privaten verifizierten Run-Roots akquiriert. Nach
erfolgreichem Framework-Fetch und Provenance-Checks wird er per atomarem
No-Replace-Rename nach `$CONNECTOR_COMPONENT_CACHE/sources` übertragen;
anschließend wird der endgültige Pfad erneut mit dem Framework-Provenance-Guard
geprüft. Dadurch steht der frische Checkout dem HAProxy-Snapshot zur Verfügung,
ohne einen bestehenden Cache-Eintrag wiederzuverwenden oder zu überschreiben.
Apache bleibt bewusst auf seinem regulären nativen Pfad, der weiterhin sein
geprüftes APR-util-Tupel benötigt.

Der Parent-Component-Preparer zeichnet jetzt auf, ob eine Git-Quelle rekursiv
akquiriert wurde. Nur `coreruleset` wählt `--no-recurse-submodules`; alle
generischen Git-Komponenten behalten ihren bestehenden rekursiven Clone- und
Submodule-Update-Pfad. Die CRS-Cache-Identität enthält den nichtrekursiven
Mode, sodass ein alter rekursiver CRS-Checkout nicht wiederverwendet werden
kann. Frische und wiederverwendete nichtrekursive CRS-Checkouts schlagen
fail-closed fehl, wenn nullterminierte lokale `submodule.*`-Metadaten oder eine
`.git/modules`-Registry vorliegen. Das verhindert den Zustand an der Quelle;
es löscht keine Konfiguration nach der Akquisition und ändert nicht den
Framework-Provenance-Guard.

## Geänderte Dateien

- Vier `test-connectors-*.yml`-Workflows.
- `ci/provisioning/components/prepare-runtime-components.py` sowie
  fokussierte Workflow-/Python-/Cache-Contract-Tests einschließlich
  `tests/test_runtime_component_cache_contract.py`.
- `ci/runtime/lifecycle/promote-fresh-crs-source-to-component-cache.sh` und
  `.py` sowie `tests/test_runtime_env_snapshot_contract.py` für den begrenzten
  Fresh-CRS-Transfer und den Provenance-Check nach dem Transfer.
- Dieses englische/deutsche Change-Record-Paar und seine Archiv-Indizes.

Kein Connector-Source, Capability-Manifest, Lifecycle-Runner, Framework/MRTS-
Source, Gitlink, Dependency-Lock, Ruleset oder NGINX-Workflow ist Teil dieser
Änderung.

## Ausgeführte Befehle

- `ConnectorModeWorkflowContractTest` plus `PythonVersionContractTest`
  bestanden: `31` Tests. Sie prüfen die geschlossene 20-Cell-Topologie, die
  aktuellen Gitlinks, den hash-gesperrten Installationspfad, die direkten
  Trigger und den HAProxy-Snapshot-Source-Root-Guard.
- APR-util-/Provenance-/Static-/Snapshot-Controls bestanden: `43` Tests.
- `RuntimeComponentCacheContractTest` bestand: `47` Tests. Die fokussierte
  Preparation-Suite bestand: `41` Tests. Sie decken die nur-für-CRS geltende
  nichtrekursive Akquisition, die nullsichere lokale Config-Prüfung, die exakt
  gepinnte Revision, Wiederholung/Wiederverwendung, den Rebuild eines
  kontaminierten Legacy-Caches, fehlgeschlagenes Staging-Cleanup und ein echt
  rekursives Generic-Component-Control ab.
- `make PYTHON=/root/git/ModSecurity-conector/.venv/bin/python
  check-ci-security-contract` bestand: `97` Tests und `4` erwartete
  Environment-Capability-Skips; die Tool-Lock-Prüfung ist validate-only.
- Python-Kompilierung und `git diff --check` bestanden.
- PyYAML parste alle vier Workflows. ShellCheck erhielt alle `42` literalen
  Bash-`run:`-Blöcke über stdin; jeder endete mit `0`. Blöcke mit
  GitHub-Ausdrücken bleiben ausschließlich unter Hosted-actionlint autoritativ.
- Eine frische private virtuelle Umgebung installierte die Framework-
  `requirements-ci.lock` mit `--require-hashes` und `--only-binary=:all:`, lud
  PyYAML `6.0.3` und bestand `python -m pip check`.

## Security-Auswirkung

Die Workflows sind PR-sicher aufgebaut: top-level `permissions: contents:
read`, immutable Full-SHA-Action-Pins, rekursiver Checkout mit
`persist-credentials: false` und kein user-kontrollierter Ref in einem Shell-
Befehl. Die Event-Head-SHA wird ausschließlich als deklarativer Checkout- und
Revision-Gleichheitswert verwendet und nie in einen Shell-Body interpoliert.
Unsupported-Routen führen nur eine Parser-Abweisung unter dem privaten
Runner-Temp-Root aus; ein Rejection-Log ist ausschließlich diagnostisch und
kein Build-/Evidence-Artifact wird hochgeladen. Statische Contract-Routen
geben sich nicht als Host-Runtime-Evidence aus. Jede der elf Runtime-Cells und
drei Contract-Cells verwendet die hash-gesperrten CI-Requirements des
Frameworks und scheitert nach der Prüfung der unveränderlichen Gitlink-
Revisionen bei einem ungültigen Dependency-Set fail-closed. Keine neue
Workflow-Route ruft den veränderlichen Development-Bootstrap auf.

## Runtime-Evidence

Vor der Implementierung wiesen alle 18 ausgewählten/`unknown`/`_template`
negativen Runner-Versuche für die sechs unsupported Cells mit Exit `2` ab und
erzeugten keinen Build-Root. Der Framework-Contract bleibt statische Evidence.

Die frische All-Target-Component-Vorbereitung wurde in einem neuen privaten
Build-/Source-/Cache-Root ausgeführt. Framework
`1260aaae411ecf88cf50dc480b80e2e20ac47901` wählte APR-util `1.6.5`; der
frische Archiv-SHA-256 lautet
`96de1dd6f6a0476d2d2e7964926d8c1ddc3bb0e210e1b1812d3ba5a454a392e2`.
Apache/No-CRS/No-MRTS `action_deny_phase1` bestand anschließend mit HTTP
`403`. Der alte APR-util-`1.6.4`-HTTP-`404`-Fehler des PR-Heads ist damit durch
aktuelle Master-Evidence überholt; `FND-FRAMEWORK-0067` wird durch diesen
Parent-Task nicht verändert.

Die vorhergehende rekursive CRS-Akquisition wurde gegen die freigegebene
Revision `55b09f5acfd16413e7b31041100711ceb7adc89c` reproduziert: Sie erzeugte
lokal `submodule.active .`, und der unveränderte Framework-Guard wies den
Checkout korrekt mit Exit `77` ab. Der neue nur-für-CRS geltende
nichtrekursive Pfad erreicht denselben freigegebenen Commit, liefert
`recursive_submodules=false`, lässt
`git config --local --null --get-regexp '^submodule\\.'` leer (Git-Exit `1`),
erzeugt keine `.git/modules` und wird vom unveränderten Framework-
`prepare-crs.sh`-Guard akzeptiert. Die absichtlich kontaminierte negative
Fixture liefert weiterhin Exit `77`; generische Komponenten, die Submodules
benötigen, bleiben rekursiv. Dies ist die lokale Reparatur für
`FND-PARENT-0128`, kein Guard-Bypass.

Die fokussierten `action_deny_phase1`-Controls für Apache und HAProxy mit
`with-crs/no-mrts` bestanden jeweils mit HTTP `403` unter der reparierten
Source-Topologie. Danach vervollständigte die Runtime-Evidence im sauberen
Worktree alle acht Apache/HAProxy-Mode-Cells: Die vier No-MRTS-Enforcement-
Controls lieferten HTTP `403`, während die vier With-MRTS-DetectionOnly-
Controls `action_allow_phase1_pass` ausführten und HTTP `200` mit ausgeführtem
nativen Control, aber ohne Enforcement-Claim lieferten. Die HAProxy-Workflows
legen `BUILD_ROOT` nun unter `$cell_root/verified/build` und erfüllen damit
den bestehenden Verified-Root-Guard; ein `XDG_STATE_HOME`-Workaround wurde
nicht hinzugefügt. Diese lokale Acht-Mode-Evidence ist für den Task erhalten,
ersetzt aber keine Exact-Head-Hosted-Runs.

### Diagnose der alten Hosted-Runs

| Alter Run | Jobs / erster kausaler Schritt | Einordnung auf aktuellem Master |
| --- | --- | --- |
| `31616687887` | Apache `94181133426`, Provision host component: APR-util `1.6.4` HTTP `404` | durch aktuelle Framework-APR-util-`1.6.5`-Vorbereitung und Apache-Runtime-Nachweis überholt |
| `31616687903` | Apache/HAProxy: APR-util `1.6.4` HTTP `404`; Envoy/Traefik/lighttpd: `ModuleNotFoundError: No module named 'yaml'` | APR-Fehler überholt; YAML-Pfad lokal durch hash-gesperrte `requirements-ci.lock` behoben |
| `31616687995` | Apache/HAProxy: APR-util `1.6.4` HTTP `404` | überholt; der reparierte lokale CRS-Pfad ermöglicht einen erforderlichen frischen Exact-Head-Rerun |
| `31616688052` | Apache/HAProxy: APR-util `1.6.4` HTTP `404` | überholt; der reparierte lokale CRS-Pfad ermöglicht einen erforderlichen frischen Exact-Head-Rerun |

## Bekannte Einschränkungen

Lokale `actionlint`- und `zizmor`-Binaries sind nicht verfügbar und wurden
nicht heruntergeladen oder installiert. Das installierte ShellCheck-Binary
kann die Workflow-/YAML-Analyse von actionlint nicht ersetzen. Ein lokales
statisches Ergebnis beweist weder GitHub-Hosted-Runner-Verhalten noch
Connector-Runtime-Erfolg oder Exact-PR-Head-Sicherheitsdurchsetzung.

Die bereits vorhandene Updater-Exact-Inventory-Regression bleibt außerhalb der
autorisierten Pfadliste: Ihre Korrektur würde eine nicht zusammenhängende
Testorakel-Änderung und Änderungen an einem bestehenden Updater-Workflow/-Tool
erfordern.

Die frischen lokalen Controls verwendeten CPython `3.14.4`; die Hosted-
Workflows erwarten `3.14.6`. Daher behauptet dieser Record keine exakte
Interpreter-Äquivalenz.

## Verbleibende Risiken

`FND-PARENT-0128` ist lokal behoben; die verbundene With-MRTS-Semantik- und
HAProxy-Root-Korrektur ist lokal ausgeführt, aber Release/Integration bleibt
blockiert, bis Exact-Head-Hosted-Cells bestehen. Framework/MRTS-Source und der
fail-closed Provenance-Guard bleiben unverändert. actionlint/zizmor, Required
Checks, Sonar-Disposition und die gesamte Hosted-Matrix-Evidence sind weiterhin
unverifiziert. Envoy-, Traefik- und lighttpd-MRTS-Cells bleiben ausdrücklich
unsupported, bis eine unabhängig autorisierte Capability- und Evidence-
Änderung existiert. Kein Fehler darf durch Abschwächung negativer,
statischer-Contract-, Cleanup- oder Security-Guards verdeckt werden.

## Nicht ausgeführte Prüfungen mit Begründung

- Lokale actionlint-, actionlint-vermittelte ShellCheck- und zizmor-Scans: ihre
  gepinnten Binaries fehlen; Tool-Fetch liegt außerhalb der lokalen
  Validierungsautorität dieses Tasks. Stattdessen sind Exact-Head-Hosted-Checks
  erforderlich.
- Exact-Head-Hosted-Connector-Matrix: Sie steht bis zu einem gepushten
  korrigierten Head aus; die vollständige Acht-Mode-Lokalserie im sauberen
  Worktree ist abgeschlossen, beweist aber kein Hosted-Runner-Verhalten.
- Corrected-Head-PR-Checks, SonarQube-Cloud-Anwendbarkeit und Ready-for-Review-
  Disposition: Es wurde kein korrigierter Commit gepusht; Merge und Auto-Merge
  bleiben ausdrücklich außerhalb des Scopes.

## Finaler Diff- und Review-Status

Dies bleibt ein lokaler Remediation-Record. Der normale Master-Merge behielt
den aktuellen Framework-Gitlink bei; es gibt keinen task-eigenen Gitlink-Diff.
Die Parent-CRS-Reparatur, ihre fokussierten Regressionen, die aktuelle
APR-util-Provenance, die HAProxy-Verified-Root-Korrektur und die vollständigen
sauberen Acht-Mode-Runtime-Controls bestanden lokal. Die finale Prüfung muss
weiterhin einen veröffentlichten exakten Commit-Head, Remote-Branch, PR-Head,
vier Hosted-Workflow-Runs, alle 20 Cells, actionlint, ShellCheck, zizmor,
Required Checks und die Sonar-Anwendbarkeit prüfen, bevor PR #279 auf Ready for
Review gesetzt wird. Kein Push, keine Ready-Umstellung, kein Merge und kein
Auto-Merge sind hier verzeichnet.

## Nachtrag vom 2026-08-15: Sonar-Duplizierung und Beibehaltung als Draft

### Motivation

Der vorherige PR-#279-Head zeigte `1.6%` New-Code-Duplizierung neben `0 New
issues`, `0 Security Hotspots` und `0.0% Coverage on New Code`. Der Nutzer
verlangte literal null angezeigte Werte, eine Aktualisierung vom aktuellen
`master` und die Beibehaltung als Draft, solange weitere Arbeit aussteht.

### Akzeptanzkriterien

- Nur die nachgewiesene task-eigene Duplizierung entfernen, ohne Sonar-
  Konfiguration, Exclusion, Suppression, `NOSONAR`, Testabschwächung oder
  Coverage-Abkürzung.
- `origin/master` `55e45726a39bebd3f33aea87807419a882cd3ea8` normal in den
  bestehenden Branch mergen, ohne Rebase, Force-Push, Default-Branch-Push,
  Merge oder Auto-Merge.
- PR #279 offen als Draft belassen und nach der Veröffentlichung ein neues
  Exact-Head-Sonar-Ergebnis einholen; eine lokale Berechnung ist kein Sonar-
  Ergebnis.

### Technische Entscheidungen

Sonar ordnete alle 32 duplizierten New-Code-Zeilen
`tests/test_runtime_component_cache_contract.py` zu: zwei lokale Git-Command-
Mocks waren äquivalent. Commit `f1f7bb615f89a8d17e0e1193d368ecae79d3a805`
extrahiert sie in `_local_component_runner`; jeder Test übergibt weiterhin
eigenen Upstream, gepinnten Commit, Branch, erwartete URL, ursprünglichen
Command-Runner und `clone_modes`-Receipt. `--no-recurse-submodules` und
`--recursive` werden daher weiterhin unabhängig geprüft.

Der normale Refresh-Merge ist `c6045f289b1b92d062732d552968c170f1c23a0f` mit
den Parents `dd92b27c4f5189abc4e0658df01ad1995a65209d` und
`55e45726a39bebd3f33aea87807419a882cd3ea8`. PR #279 wurde zu Draft
konvertiert. Framework- und MRTS-Source sowie Parent-Gitlinks bleiben außerhalb
dieses Follow-ups.

### Security-Auswirkung

Dieser test-only Maintainability-Refactor bewahrt Provenance-, Runtime-Root-,
Dependency-Lock-, CI-Permission-, Negative-Control- und Cache-Integrity-
Assertions. Kein Security-Control, keine Workflow-Permission, Download-Regel
oder Test-Erwartung wurde abgeschwächt.

### Geänderte Dateien

- `tests/test_runtime_component_cache_contract.py`
- `reports/audits/change-records/CR-20260812-connector-mode-workflow-coverage.md`
- `reports/audits/change-records/CR-20260812-connector-mode-workflow-coverage.de.md`

### Tests und tatsächliche Ergebnisse

`/root/git/ModSecurity-conector/.venv/bin/python -B -m unittest -q
tests.test_runtime_component_cache_contract` bestand: 47 Tests in 39.718s.
`git diff --check` bestand vor den Dokumentationsänderungen. Sonars vorherige
exakte Messung waren 32 neue duplizierte Zeilen, `1.6129032258064515%`; die
nächste Hosted-Analyse muss `0.0%` für den neuen exakten PR-Head verifizieren.

### Runtime-Evidence

Für diesen test-only Refactor lief keine Connector-Runtime. Der Contract-Test
validiert gemockte Checkout-Pfade, nicht Hosted-Runner- oder Connector-Runtime-
Verhalten.

### Nicht ausgeführte Prüfungen

Neue Exact-Head-GitHub-Actions-, SonarQube-Cloud-, actionlint-,
actionlint-vermittelte-ShellCheck- und zizmor-Ergebnisse existieren bei diesem
Record-Update noch nicht und müssen nach dem normalen Branch-Push beobachtet
werden. Kein Package- oder Tool-Download ersetzte Hosted-Checks.

### Bekannte Einschränkungen

Die vorhandene `0.0%`-Coverage-Anzeige beruht auf keinem importierten New-Code-
Coverage-Report, nicht auf Runtime-Coverage. Nur die Exact-Head-Sonar-Analyse
nach dem Push kann die Remote-Duplication-Berechnung verifizieren.

### Restrisiken

Sonar kann den aktualisierten Source anders klassifizieren. Unabhängig von
bestandenen Checks bleibt PR #279 Draft, weil der Nutzer erklärt hat, dass vor
jeder Master-Integration weitere Arbeit erforderlich ist.

### Finaler Review-Status

Der Source-Refactor ist lokal committet, sein fokussierter Test besteht und der
normale Master-Merge ist lokal vorhanden. Veröffentlichung und Exact-Head-
Verifikation stehen aus; keine Ready-Umstellung, kein Merge und kein Auto-Merge
sind autorisiert.

## Zweiter Nachtrag vom 2026-08-15: Framework-Pin beim Master-Refresh

### Motivation

Der erste aktualisierte Head, `e0845a6e0f5ce37b713007640c7f68231b26c2fb`,
erreichte bei SonarQube Cloud Quality Gate `OK`, null neue duplizierte Zeilen,
`0.0%` Duplizierung, null neue Issues und null neue Security Hotspots. Seine
vier Connector-Mode-Matrizen und `actionlint` scheiterten dennoch vor der
Runtime: Der normale Master-Merge änderte den Parent-Framework-Gitlink auf
`01952978772995c054ba6a4cba86adc5d0cd1e7d`, während die PR-Workflows und ihr
Contract weiter `1260aaae411ecf88cf50dc480b80e2e20ac47901` erwarteten.

### Akzeptanzkriterien

- Die bestehenden exakten, fail-closed Parent-zu-Framework- und Framework-zu-
  MRTS-Revision-Checks bewahren.
- Alle Connector-Mode-Workflows und ihren Security-Contract ausschließlich mit
  dem bereits gemergten Parent-Gitlink abgleichen.
- Den lokalen Security-Contract erneut ausführen und nach der Korrektur neue
  Exact-Head-Hosted-Evidence erhalten; den PR als Draft belassen.

### Technische Entscheidungen

Commit `1855ed8bc9e6485d80ecdf373d33a6a0118b4646` ändert nur die vier
`EXPECTED_FRAMEWORK_SHA`-Werte und `CONNECTOR_MODE_FRAMEWORK_SHA` auf
`01952978772995c054ba6a4cba86adc5d0cd1e7d`. Der ausgecheckte Framework-Commit
hat den unveränderten verschachtelten MRTS-Gitlink
`615b13bacbd008562c17408246c41ab27dca3104`; daher bleibt
`EXPECTED_MRTS_SHA` exakt und unverändert. Dies ist keine Framework-, MRTS-
oder Parent-Gitlink-Source-Änderung.

### Security-Auswirkung

Die Korrektur stellt den immutablen Revision-Check wieder her, statt ihn zu
umgehen. Sie lässt PR-Trigger, read-only Permissions, exakten PR-Head-Checkout,
`persist-credentials: false`, SHA-gepinnte Actions und die No-Secret/No-Write-
Boundary unverändert.

### Geänderte Dateien

- `.github/workflows/test-connectors-no-crs-no-mrts.yml`
- `.github/workflows/test-connectors-no-crs-with-mrts.yml`
- `.github/workflows/test-connectors-with-crs-no-mrts.yml`
- `.github/workflows/test-connectors-with-crs-with-mrts.yml`
- `tests/test_ci_security_workflows.py`
- dieses englisch/deutsche Change-Record-Paar

### Tests und tatsächliche Ergebnisse

`/root/git/ModSecurity-conector/.venv/bin/python -B -m unittest -q
tests.test_ci_security_workflows` bestand: 35 Tests in 2.631s.
`make PYTHON=/root/git/ModSecurity-conector/.venv/bin/python
check-ci-security-contract` bestand: 110 Tests in 34.308s mit vier erwarteten
Environment-Capability-Skips. Der Cache-Contract bestand ebenfalls: 47 Tests
in 34.140s. `git diff --check` bestand vor diesem Dokumentations-Update.

### Runtime-Evidence

Die fehlgeschlagenen ersten aktualisierten Matrix-Jobs erreichten keine
Connector-Runtime; die späteren fehlenden Evidence-Variablen waren Cascade-
Failures, nachdem die beabsichtigte Revision-Assertion das Setup stoppte. Der
korrigierte Head benötigt frische Hosted-Runtime-Evidence.

### Nicht ausgeführte Prüfungen

Die korrigierten Exact-Head-GitHub-Actions-, SonarQube-Cloud-,
actionlint/ShellCheck- und zizmor-Ergebnisse stehen bis zum normalen Branch-
Push aus. Das erste aktualisierte Sonar-Ergebnis ist Evidence für die
Duplication-Reparatur, nicht dafür, dass der korrigierte Framework-Pin alle
Hosted-Jobs abgeschlossen hat.

### Bekannte Einschränkungen

Sonars `new_coverage`-Measure bleibt nicht vorhanden; die angezeigte `0.0%`
Coverage ist kein Runtime-Coverage-Anspruch. Kein lokaler Check kann die
Hosted-Matrix- und Scanner-Ergebnisse des korrigierten Heads ersetzen.

### Restrisiken

Die gewählte Framework-Revision kann ein unabhängiges Runtime-
Kompatibilitätsproblem zeigen, nachdem die Revision-Verifikation besteht. Ein
solches Problem wird weder angenommen noch verborgen; PR #279 bleibt Draft,
während der Nutzer weitere Arbeit abschließt.

### Finaler Review-Status

Der Fehler hat eine exakte, security-reviewte Ursache und eine enge lokal
validierte Korrektur. Normale Veröffentlichung und neue Exact-Head-
Verifikation sind die verbleibenden Schritte; keine Ready-Umstellung, kein
Merge und kein Auto-Merge sind autorisiert.

## Zwischen-Update vom 2026-08-23: kanonische Connector-Abdeckungsansicht

### Motivation

Der Nutzer verlangte ein Zwischen-Update von PR #279 auf aktuellem `master`,
das zeigt, was jeder Connector je Framework-Phase und -Bereich erreicht, statt
ein wie ein Zehn-Fall-Smoke wirkendes Ergebnis zu zeigen. Die MRTS-Connector-
Unterstützung ist weiter in Arbeit; fehlende Host- oder MRTS-Evidence darf daher
nicht zu einem Pass werden.

### Akzeptanzkriterien

- PR #279 durch den normalen lokalen Merge von `origin/master`
  `7c403fada21de4547259fef1dc4a1b079cb0cb25` fortführen und den Draft-Status
  bewahren.
- Die kanonische Framework-No-CRS-Auswahl für die native no-CRS/no-MRTS-Route
  verwenden und jeden ausgewählten Katalogfall je Connector, Phase und Bereich
  in jeder Mode-Workflow-Summary darstellen.
- `PASS`, `FAIL`, `BLOCKED`, `UNSUPPORTED`, `NOT_EXECUTED` und
  `NOT_APPLICABLE` unterscheiden; Auswahl oder fehlende MRTS-Routen nicht als
  Ausführung darstellen.
- Native Routen, Revisions-Pins, PR-Sicherheit und die geschützte NGINX-Grenze
  bewahren, ohne Framework-/MRTS-Source oder Gitlinks zu ändern.

### Technische Entscheidungen

Der normale lokale Merge ist `e8c391843beb1306f16d67e0e58e234d9b7a1548`. Der
Parent-Gitlink zeichnet jetzt Framework
`c40e924ec5c341032908e0082feba1d37ed1dfda` auf, dessen MRTS-Gitlink
weiterhin `615b13bacbd008562c17408246c41ab27dca3104` bleibt.

`test-connectors-no-crs-no-mrts.yml` ruft jetzt
`make "no-crs-baseline-$CONNECTOR"` auf und ersetzt damit nur seinen früheren
Zwei-Fall-Runtime-Smoke. Der neue Parent-Helper
`ci/runtime/lifecycle/summarize-connector-mode-coverage.py` nutzt den
gepinten Framework-Selektor und das aktuelle Connector-Capability-Manifest;
er kopiert keinen Framework-Fallkorpus. Der kanonische No-CRS-Katalog hat 166
Fälle über die Phasen `0` bis `5` und 24 Bereiche; alle werden mit
Selection-Status und Grund dargestellt.

Nur zehn Katalogeinträge besitzen ein `runner_case`; 156 haben keine
materialisierbare Runner-Fixture. Die native Route führt daher ihre
materialisierbaren ausgewählten Fixtures aus und die übrigen Zeilen bleiben je
nach Fall `NOT_EXECUTED`, `UNSUPPORTED`, `NOT_APPLICABLE` oder `BLOCKED`.
CRS/MRTS-Summaries zeigen den vollständigen No-CRS-Katalog als Inventar, nicht
als CRS/MRTS-Runtime-Evidence.

Die 20 bestehenden Workflow-Cells bleiben fünf Nicht-NGINX-Connectors über
vier Profile. Ihre Summary listet alle 24 Connector/Profile-Routen: NGINX ist
`PROTECTED_SEPARATE`, wird hier nicht geplant und ist nie ein Pass. Die
CRS/no-MRTS-Zeilen von Envoy, Traefik und lighttpd sind `RUNTIME_ROUTE`; ihre
MRTS-Zeilen bleiben `EXPECTED_UNSUPPORTED`. Kein Provisioning-Target,
Connector-Source, Capability-Manifest, Dependency, Framework-/MRTS-Source oder
Gitlink wurde geändert.

### Security-Auswirkung

Alle vier Summaries laufen erst nach erfolgreicher exakter Framework-/MRTS-
Revisionsvalidierung. Der Helper nutzt den sicheren GitHub-Step-Summary-Writer;
er liest Runtime-Evidence nur nach erfolgreicher kanonischer Validation, bindet
`result.json` und jeden `results.jsonl`-Record an ausgewählten Connector, Phase
und Bereich, weist doppelte oder außerhalb des Plans liegende Records ab und
behält `PASS` nur mit `live_executed=true`. Der kanonische Final-Status wird
vor dem alten direkten Summary-Write über eine Allowlist begrenzt. Die
Workflows behalten `pull_request`, `permissions: contents: read`, immutable
Action-Pins, `persist-credentials: false`, feste Matrix-Werte, keine Secrets
und kein Write-Token. Das fokussierte Workflow-Review bestätigte keinen Fund
mit hoher oder kritischer Auswirkung.

### Geänderte Dateien

- `.github/workflows/test-connectors-no-crs-no-mrts.yml`
- `.github/workflows/test-connectors-no-crs-with-mrts.yml`
- `.github/workflows/test-connectors-with-crs-no-mrts.yml`
- `.github/workflows/test-connectors-with-crs-with-mrts.yml`
- `ci/runtime/lifecycle/summarize-connector-mode-coverage.py`
- `tests/test_connector_mode_coverage_summary.py`
- `tests/test_ci_security_workflows.py`
- dieses englische/deutsche Change-Record-Paar

### Tests und tatsächliche Ergebnisse

`/root/git/ModSecurity-conector/.venv/bin/python -B -m unittest -v
tests.test_connector_mode_coverage_summary tests.test_ci_security_workflows`
bestand: 48 Tests. Sie decken einen all-166-ähnlichen Plan, Demotion von
erfundenem `PASS`, gültiges Live-`PASS`, Routenklassifizierungen, Ablehnung
doppelter Evidence, Reporting des Validation-Ergebnisses und den gehärteten
Summary-Writer-Pfad ab.

`make PYTHON=/root/git/ModSecurity-conector/.venv/bin/python
check-ci-security-contract` bestand: 133 Tests mit fünf erwarteten
Environment-Capability-Skips; validation-only Checks wurden für `actionlint`,
`zizmor` und `gitleaks` abgeschlossen. PyYAML parste alle vier Workflows und
`git diff --check` bestand.

### Runtime-Evidence

Für diese Zwischen-Summary-Änderung wird keine neue lokale Connector-Host-
Runtime behauptet. Der Selektor beweist die vollständige 166-Zeilen-Ansicht,
nicht die Live-Ausführung aller 166 Fälle. Exact-Head-Hosted-Evidence ist für
tatsächliche materialisierte Ergebnisse erforderlich.

### Nicht ausgeführte Prüfungen

Direkte lokale `actionlint`- und `zizmor`-Läufe waren nicht möglich, weil ihre
Binaries fehlen; kein Tool wurde heruntergeladen. Vollständige Connector-
Runtime und der komplette Live-166-Fall-Lauf können aus diesem Task-Worktree
nicht festgestellt werden, der bewusst kein initialisiertes Framework-
Submodule hat und Framework/MRTS nicht ändert. Hosted Actions, SonarQube Cloud
und Exact-Head-Coverage-/Duplication-Evidence stehen bis zum normalen
PR-Branch-Push aus.

### Bekannte Einschränkungen

Dem Framework fehlen derzeit Runner-Fixtures für 156 kanonische Katalogzeilen.
Die vollständige Summary ist eine Fähigkeits-/Evidence-Ansicht, keine
Behauptung, dass jeder Connector jeden Framework-Fall live ausgeführt hat. Die
MRTS-Connector-Abdeckung bleibt ein Zwischenstand; der Nutzer verlangte, dass
PR #279 bis zu separater Arbeit Draft bleibt.

### Restrisiken

Der Hosted-Run kann Connector-/Runtime-Inkompatibilitäten zeigen, sobald native
Routen die aktualisierte Baseline konsumieren. SonarQube Cloud kann den neuen
Helper oder die Tests anders klassifizieren. Keine dieser Möglichkeiten wird
von der Summary verborgen; die PR bleibt Draft und keine Master-Integration,
Ready-Umstellung, kein Merge und kein Auto-Merge sind autorisiert.

### Finaler Review-Status

Der lokale Master-Refresh, die Workflow-Änderung, der Summary-Contract, das
fokussierte Security-Review, die normale Branch-Veröffentlichung und die
PR-Head-Verifikation sind abgeschlossen. Exact-Head-GitHub-Actions zeigten
eine enge Native-Target-Caller-Auslassung, die unten beschrieben ist. Die PR
bleibt Draft, bis diese Korrektur und ihre Exact-Head-Hosted-Evidence
abgeschlossen sind.

### Hosted-Remediation-Follow-up

Der veröffentlichte PR-#279-Head
`4a10ec0b71b97fa75ce179f904158f26ab1b1b9f` zeigte drei echte
Runtime-Fehler vor ihren ausgewählten Nicht-NGINX-Runtime-Controls:
no-CRS/with-MRTS-Apache in Run `32642702812` (Job `97202139589`) sowie
with-CRS/with-MRTS-Apache und -HAProxy in Run `32642702949` (Jobs
`97202140143` und `97202139952`). Alle endeten bei
`nginx_pinned_provenance_ref_mismatch`.

Die direkten Workflow-Caller setzten `RUNTIME_COMPONENT_TARGET` nicht. Der
Provisioner wählte daher korrekt seinen fail-closed Default `all` und
validierte das geschützte NGINX-Provenance-Tupel vor einem Nicht-NGINX-Native-
Control. Dies ist ein Workflow-Caller-Scope-Defekt, kein Grund, das
NGINX-Tupel, seinen Guard, das Framework, MRTS oder einen Gitlink zu ändern.

Die Korrektur wählt in beiden MRTS-Profil-Workflows explizit `apache` für
Apache und `haproxy` für HAProxy. Eine Vertragsregression verlangt diese
exakten Werte und verbietet `all`. Dies ist ein Diagnose-Follow-up, keine
Abschlussbehauptung: fokussierte lokale Verträge und ein neuer Exact-Head-
Hosted-Run sind erforderlich, bevor die Remediation als verifiziert gilt.

### SonarQube-Cloud-Maintainability-Follow-up

Am exakten Draft-PR-#279-Head
`ca085bdc1a826271f88192f99441ac9aa81b14d6` bestand die öffentliche
SonarQube-Cloud-Quality-Gate, während ihre New-Code-Issue-Abfrage weiterhin
zwei task-eigene Code-Smells zurückgab: `python:S3776` in
`ci/runtime/lifecycle/summarize-connector-mode-coverage.py:99` (Cognitive
Complexity 28, erlaubt sind 15) und `python:S5778` in
`tests/test_connector_mode_coverage_summary.py:135`. Dieselbe Messung ergab
`0` für neue Bugs, Vulnerabilities, Security-Hotspots, duplizierte Zeilen und
duplizierte-Zeilen-Dichte. `new_coverage` fehlte in der Antwort; dieser Record
trifft daher keine Coverage-Schlussfolgerung.

Dieses Follow-up extrahiert den bestehenden JSONL-Zeilenparser und
Evidence-Record-Validator in zwei kleine Helper. Die ursprüngliche
fail-closed-Reihenfolge für fehlerhaftes JSON, Nicht-Objekte, unbekannte Fälle,
doppelte Records, Connector-/Phase-/Bereich-Mismatches und ungültige Status
bleibt erhalten. Der Exception-Test materialisiert seine sichere temporäre
Eingabe nun vor Eintritt in den Assertion-Kontext. Es werden weder `NOSONAR`
noch Ausschluss, Regeländerung, Threshold-Änderung oder Quality-Gate-Änderung
eingeführt.

Die fokussierte lokale Validierung von
`tests.test_connector_mode_coverage_summary` und
`tests.test_ci_security_workflows` bestand mit 48 Tests. Ein frisches
unabhängiges Security-Review fand keinen neuen Kandidaten oder Bypass: die
strukturierte Evidence-Grenze und der sichere Summary-Pfad bleiben unverändert.
Dies bleibt ein Zwischen-Update: SonarQube Cloud und Hosted Checks müssen auf
dem normalen Folge-PR-Head erneut beobachtet werden, bevor die zwei Befunde
als behoben gelten. PR #279 bleibt Draft; keine Ready-for-review-Umstellung,
kein Merge, kein Auto-Merge, kein Framework-Write und kein MRTS-Write sind
autorisiert.

### Exact-Head-Runtime-Follow-up: wahrheitsgemäßer Partial-Status, CRS-Setup und Lighttpd-Stock-Build

Der exakte Hosted-Head `56b1f984759389cf63eb6f3eda4add1962a21491` zeigte drei
getrennte Parent-only-Follow-ups. Das No-CRS-Publikations-Gate akzeptierte auch
nach kanonischer Validierung nur `PASS`. Ein gültiges `NOT_EXECUTED` für das
vollständige Kataloginventar konnte daher generisch fehlschlagen, statt als
nicht-promotendes partielles Ergebnis dargestellt zu werden. Die Korrektur
bewahrt nur validiertes `NOT_EXECUTED` als `partial`; `PASS` bleibt der einzige
`complete`-Status und `FAIL`, `BLOCKED`, `UNSUPPORTED`, `NOT_APPLICABLE`,
ungültige Evidenz, symlinked Ergebnisse oder ein fehlgeschlagener Validator
bleiben fehlschlagend.

Das aktualisierte Aggregat bewahrt jeden Connector-Status und meldet `PARTIAL`,
wenn irgendeine validierte Zeile `NOT_EXECUTED` ist. Es promotet keinen nicht
ausgeführten Fall zu `PASS`. Der Summary-Renderer bewahrt nun außerdem
Framework-Phase `0`, statt sie als `unknown` zu behandeln. Ein katalogbasierter
Vertrag lädt den aktuellen read-only-Framework-Katalog und verlangt für jede
aktuelle Fall-ID eine terminale Zeile für jeden Connector mit konkreter Phase
und Bereich.

Die with-CRS/with-MRTS-Cells von Apache und HAProxy hatten einen privaten
Source-Root initialisiert, aber weder CRS provisioniert noch `CRS_SOURCE_DIR`
exportiert. Der erste Successor-Head `c098b52cad2faf8d4238315842b52c3c22df746e`
korrigierte diese Auslassung: Sein begrenzter Fresh-CRS-Schritt endete
erfolgreich und Apache erreichte seinen Runtime-Control. Der HAProxy-Control
wies diese erste frische Quelle danach korrekt zurück, weil sie noch unter
`verified/crs-fresh-source` statt unter dem vom Snapshot verlangten Root
`$CONNECTOR_COMPONENT_CACHE/sources` lag. Die ausstehende Parent-only-
Remediation behält den bestehenden gepinnten Fetch und seine Provenance-Checks
bei, führt dann einen atomaren No-Replace-Transfer in diesen privaten
Cache-Root aus und startet den Framework-Provenance-Verifier erneut, bevor die
endgültigen Pfade exportiert werden. Erwartbar nicht unterstützte Envoy-,
Lighttpd- und Traefik-Zeilen betreten diesen Zweig nicht. Kein Framework-/MRTS-
Source, Gitlink, NGINX-Guard, Pin-, Provenance- oder Cache-Containment-Control
wird geschwächt. Hosted-Successor-Proof für diesen Transfer steht noch aus.

Für ein vorhandenes No-CRS-Ergebnis, dessen kanonischer Validator nicht
erfolgreich war, zeigt die Summary jetzt nur ein begrenztes, nicht-promotendes
Terminal-Signal: den allowgelisteten Final-Status und, wenn strukturell
gebunden, die erste fehlerhafte oder blockierte Fall-ID mit Phase, Bereich und
Status. Sie veröffentlicht weder rohe Runner-Gründe noch Logs, ändert keinen
Terminal- oder Fall-Status und behandelt fehlerhaftes nicht-UTF-8-JSONL als
fehlendes optionales Detail. `FND-PARENT-0217` verfolgt die fehlende Hosted-
Diagnose-Evidenz, die zu dieser begrenzten Parent-Summary-Korrektur führte.

Der gleiche Exact-Head zeigte einen Lighttpd-Stock-Build-Fehler: Der generische
Response-Start-Pfad rief einen Host-Transaction-Emitter auf, dessen Definition
innerhalb der gepatchten Streaming-Hook-Bedingung lag. Die enge C-Korrektur
verschiebt nur die generischen Header-Helper in den gemeinsamen
Kompilierungsscope und hält Response-Body-Helper ABI-geschützt. Sie bewahrt das
Opt-in-Verhalten, eine servergenerierte gebundene ID,
`http_header_response_set` und den Pre-Commit-Guard.

Die aktuelle fokussierte lokale Validierung bestand: 88 Summary-/Matrix- /
Katalog-/Workflow-/CRS-Tests sowie 85 Lighttpd-/Workflow-Sicherheits-Tests mit
zwei erwarteten Namespace-Skips. `git diff --check` bestand. Der isolierte
Task-Worktree blockiert einen nativen Lighttpd-Build korrekt an seiner
absichtlich nicht initialisierten Framework-Harness (`common.sh`, Exit `77`);
er initialisierte weder Framework noch MRTS und simulierte keinen Build. Ein
frisches kombiniertes Sicherheitsreview fand keinen reportablen Fund.

`FND-PARENT-0213`, `FND-PARENT-0214` und `FND-PARENT-0215` bleiben
`in_progress`; `FND-PARENT-0216` dokumentiert separat das Hosted-
Dependency-Download-Rate-Limit von No-CRS/With-MRTS-HAProxy, während
`FND-PARENT-0217` die No-CRS-Terminal-Diagnose-Evidenzlücke dokumentiert.
Exact-Successor-
Hosted-Lighttpd-, No-CRS- und with-CRS/with-MRTS-Apache-/HAProxy-Evidenz sowie
Successor-Head-SonarQube-Cloud-Evidenz sind weiterhin erforderlich. Dies ist
nur ein Draft-Zwischen-Update: Keine Ready-Umstellung, kein Merge, Auto-Merge,
Framework-Write, MRTS-Write oder Gitlink-Update ist autorisiert.

## Follow-up vom 2026-08-23: Sonar-Nullstellungs-Korrektur für das Cache-/Summary-Update

Der exakte Draft-PR-#279-Head
`d636753043d4e3fca7df421fce65bbc5b16a8c62` bestand das öffentliche
SonarQube-Cloud-Quality-Gate, aber seine New-Code-Schnittstellen meldeten noch
zwei OPEN-Code-Smells: `python:S1192` bei
`ci/runtime/lifecycle/summarize-connector-mode-coverage.py:138` für vier
`result.json`-Literale und `python:S5713` bei `:199` für ein redundantes
`UnicodeError` neben `ValueError`. Neue Bugs, Vulnerabilities,
Security-Hotspots und die Duplikatzeilen-Dichte waren null; `new_coverage`
fehlte und wird nicht abgeleitet. Dies ist das getrennte `FND-SONAR-0054`,
nicht die Wiedereröffnung des früheren Cognitive-Complexity-/Test-Assertion-
Findings.

Die enge Parent-only-Korrektur ergänzt eine `RESULT_FILE_NAME`-Konstante und
verwendet sie für die vier Runtime-Result-Dateireferenzen. Außerdem entfernt
sie `UnicodeError` aus dem optionalen JSONL-Catch-Tuple, weil `UnicodeError`
und `UnicodeDecodeError` von dem bereits gefangenen `ValueError` ableiten.
Damit bleiben das Fail-soft-Verhalten für nicht-UTF-8, die Evidence-
Validierungsreihenfolge, Status-Allowlist, Symlink-Ablehnung, begrenzte
Terminaldiagnostik und die nicht-promotende PASS-Policy erhalten. Es werden
weder Sonar-Suppression, False-Positive-Markierung, Source-Exclusion,
Rule-/Threshold- oder Quality-Gate-Änderung noch Framework-/MRTS-Write oder
Gitlink-Update verwendet.

Die fokussierten 24 Summary-/Cache-Promotion-/Workflow-Verträge,
Python-Kompilierung und der volle 133-Test-CI-Security-Contract (fünf
erwartete Capability-Skips) bestanden lokal. Der bilinguale
Dokumentationschecker bleibt nur wegen 20 vorbestehender Links in das absichtlich
nicht initialisierte Framework-Submodule blockiert; die englischen/deutschen
Ergänzungen haben gleiche technische Literale und Struktur. Der normale
Successor-Commit und die SonarQube-Cloud-/Hosted-Evidenz des exakten
Successors bleiben erforderlich, bevor `FND-SONAR-0054` fixed sein kann. PR
#279 bleibt Draft: Keine Ready-Umstellung, kein Merge, Auto-Merge oder
Master-Integration ist autorisiert.

## Follow-up vom 2026-08-23: connector-spezifische CRS/no-MRTS-Job-Summary

### Ziel und Umfang

Dieses Parent-only-Zwischen-Update lässt die Job-Summary von
`.github/workflows/test-connectors-with-crs-no-mrts.yml` den aktuellen
Matrix-Connector statt der gesamten Connector-Menge beschreiben. Es ändert nur
den Parent-Workflow, seine zwei Summary-Helper, fokussierte Verträge und dieses
englische/deutsche Change-Record-Paar. Framework- und MRTS-Quellen, Gitlinks,
Pins, Actions, Permissions, Concurrency, Runtime-Targets und die HAProxy-
Artifact-Grenze bleiben unverändert.

### Summary- und Evidence-Verhalten

`summarize-connector-mode-coverage.py` rendert nun exakt die vier geordneten
`PROFILES` des validierten aktuellen Connectors ohne redundante Connector-
Spalte. `route_state()` bleibt unverändert, einschließlich des `nginx`-
Vertrags. Die vollständige Framework-Auswahl und ihre Evidence-Validierung
bleiben intern, die Markdown-Ausgabe ist nun aber die deterministische
Aggregation `Framework case counts by phase and area`, numerisch nach Phase
sortiert, mit einer Phase-`0`-Zeile und exakter Summe. Sie enthält keine
Case-IDs, Evidence-Pfade oder langen Gründe.

`summarize-with-crs-no-mrts-workflow.py` rendert getrennte Assertions-Zeilen
für Konfiguration/Start, Request/CRS und no-MRTS/Cleanup. Ein `PASS` stammt nur
aus einem festen, streng validierten strukturierten Record: Envoy, Lighttpd und
Traefik verwenden `evidence/normalized/<connector>/<run-id>/event.json`
zusammen mit `evidence/runtime/<connector>/<run-id>/runtime.json`; Apache und
HAProxy verwenden nur ihren festen lokalen `apache-summary.json`- beziehungsweise
`haproxy-summary.json`-One-Case-Vertrag. Letzterer verlangt eine explizite
`live_executed`-Attestierung, bevor die CRS-Block-Zeile `PASS` sein kann; alle
nicht belegten Konfigurations-, Allow-, Rule-, Bypass-, no-MRTS- und Cleanup-
Aussagen bleiben `NOT_AVAILABLE`.

Der Reader leitet seinen Root aus `RUNNER_TEMP`, den erwarteten Parent- und
Framework-SHAs sowie der festen Run-ID ab. Er verwendet descriptor-verankerte
no-follow-Verzeichnis-Traversierung, verlangt private owner-kontrollierte
Verzeichnisse und eine reguläre nicht-hardlinked begrenzte Datei, prüft die
Identität über den Lesevorgang und validiert JSON-Typen,
Connector-/Profile-/Run-Identität sowie relevante Statusfelder. Er konsumiert
weder Raw-Logs noch einen Evidence-gelieferten Pfad oder einen unbeschränkten
Glob; der vorhandene sichere `GITHUB_STEP_SUMMARY`-Writer bleibt unverändert.
Fehlende oder fehlerhafte Evidence ergibt `PARTIAL`, `NOT_AVAILABLE`,
`NOT_RUN` oder `CANCELLED`, nie einen erfundenen Capability-`PASS`.

Der Workflow übergibt nur die kontrollierten Argumente `--runner-temp`,
`--parent-sha`, `--framework-sha` und `--run-id` und behält `if: always()` bei.
Der HAProxy-Upload bleibt ausgeschlossen und erscheint als
`skipped_by_security_policy`; die lokale strukturierte Summary bleibt eine
getrennte fail-closed-Bewertung.

### Validierung und Begrenzungen

Der folgende fokussierte Befehl bestand mit 107 Tests:

```text
python -B -m unittest -v tests.test_connector_mode_coverage_summary tests.test_with_crs_no_mrts_runtime tests.test_ci_security_workflows
```

Er deckt connector-only-Routen, deterministische Aggregation, alle drei
vollständigen normalisierten Fixtures, konservatives Apache/HAProxy-Verhalten,
Live-Attestierungs-Gating, übersprungene/fehlgeschlagene/abgebrochene Runtime-
Zustände, fehlerhaftes JSON mit falscher Identität, unsichere Pfade, Symlinks,
Hardlinks, schreibbare Dateien und Größen-Ablehnung, die HAProxy-Upload-Grenze
und den unveränderten sicheren Summary-Writer ab. Lokale Evidence ersetzt
keinen Exact-Successor-Hosted-Runtime- oder SonarQube-Cloud-Check; beide bleiben
bis zu einem normalen Successor-Push offen. PR #279 bleibt Draft ohne
Ready-Umstellung, Merge, Auto-Merge oder Master-Integration.

## Zwischen-Update vom 2026-08-24: Framework-Szenario-Coverage und unabhängige No-CRS-Validierung

Dieser Abschnitt ersetzt die frühere connector-spezifische Summary-Beschreibung
nur für das aktuelle PR-#279-Follow-up. Es bleibt eine Parent-only-
Zwischenänderung: Framework- und MRTS-Quellen sowie Gitlinks bleiben
unverändert und PR #279 bleibt Draft ohne Ready-Umstellung, Merge, Auto-Merge,
Rebase oder Force-Push.

Die sichtbare Überschrift lautet jetzt für jede Connector-/Profilroute exakt
`### Framework test scenario coverage`. Die alten Phase-/Area- und CRS-
Family-Überschriften werden nicht gerendert. Der read-only gepinnte Framework-
Commit ist `c40e924ec5c341032908e0082feba1d37ed1dfda`: Die No-CRS-Auswahl
stammt aus `tests/cases/no-crs-baseline/catalog.json` über
`ci/checks/catalog/no_crs_baseline.py`; das aktuelle CRS-Profil-Fixture ist
`tests/cases/security/crs/crs_sqli_anomaly_block.yaml`. Der strikte Parent-
Anzeigeindex `ci/runtime/scenarios/framework-display-index.json` ist an genau
diese Framework-Revision gebunden und ordnet nur dieses reale Fixture `SQL
Injection` zu. Keine CRS-Rule-Family, kein Dateiname, keine Logzeile und kein
Freitext erzeugt eine sichtbare Kategorie.

Alle vier Workflows übergeben kontrollierte Parent-/Framework-SHAs, die
profilgebundene Run-ID und getrennte Auswahl-, Ausführungs- und
Validierungs-Outcomes an einen Renderer. Die Summary unterscheidet
`Framework test selection`, `Framework test execution` und `Framework evidence
validation`; sie berechnet Selected-, Executed-, Passed-, Failed-, Unsupported-,
Not-applicable-, Cancelled- und Not-executed-Zählungen aus dem gebundenen Plan/
den Ergebnissen. `RUN` und `PASS` verlangen reale Live-Evidence und eine
erfolgreiche unabhängige Validierung, nicht einen erfolgreichen GitHub-Step.

Das fokussierte Review fand, dass der No-CRS-Renderer noch einem
`success`-Outcome plus selbstkonsistentem Minimal-JSON vertraute. Die lokale
Korrektur ruft nun direkt den exakt gepinnten Framework-
`validate_command(..., check="all")` auf, bevor No-CRS-Evidence promotet werden
kann. Ein aufbewahrter unvollständiger synthetischer Control wird mit Exitcode
`2` abgelehnt; ein kanonischer Framework-`NOT_EXECUTED`-Control validiert ohne
Host-Runtime-`PASS`-Claim. Dieser lokale Fix wird als `FND-PARENT-0219`
verfolgt und benötigt exakten Successor-Hosted-Proof, bevor er verifiziert
werden kann.

Apache und HAProxy verwenden jetzt denselben strikten Normalizer und dasselbe
Summary-Layout, doch ihre vorhandenen Harnesses erzeugen weiterhin nur
Per-Case-`result.json`-Summaries. Sie erzeugen nicht das erforderliche
korrelierte `runtime-observation.json` für Konfiguration/Start/Erreichbarkeit,
Allow/Block/Bypass, No-MRTS und Cleanup. Die Workflows bleiben daher
fail-closed und rendern unvollständige Zustände, statt `PASS` zu erfinden;
`FND-PARENT-0218` erfasst diese blockierte Evidence-Lücke. Der HAProxy-
Raw-Runtime-Artifact-Ausschluss bleibt unverändert.

Die fokussierte lokale Validierung bestand mit 102 Tests:

```text
python -m unittest -v tests.test_connector_mode_coverage_summary tests.test_with_crs_no_mrts_runtime tests.test_ci_security_workflows
```

Die drei geänderten Python-Lifecycle-Helper bestanden außerdem `py_compile`.
Eine breitere Apache-No-CRS-Selector-Suite hat zwei umgebungsblockierte Tests,
weil der Task-Worktree absichtlich kein initialisiertes Framework-Submodule
besitzt; es wurden weder rekursive Framework-/MRTS-Initialisierung noch eine
simulierte Runtime ausgeführt. Der finale lokale Security-Diff prüfte die 12
geänderten Pfade und fand keinen verbleibenden reportierbaren Befund. Lokale
Workflow- und Exact-Successor-Hosted-Checks bleiben erforderlich, bevor der PR
als verifiziert gelten kann.

Der read-only Framework-Workflow-YAML-Checker bestand für jeden geänderten
Workflow. Der über `make check-bilingual-docs` gestartete Checker meldete
fehlende Framework-Linkziele und `make` endete mit `2`; auch
`make check-doc-links` endete mit `2`. Das absichtlich nicht initialisierte
Framework-Submodule im Task-Worktree stellt keine lokalen Ziele für diese
Links bereit; keines der Ergebnisse ist ein Change-Record-Sprach- oder
Inhaltsmismatch. Diese Dokumentationschecks sind als `blocked_environment`,
nicht als PASS-Nachweis erfasst.

## Follow-up vom 2026-08-24: Exact-Head-Sonar-New-Code-Remediation

Der exakte Draft-PR-#279-Head
`58f970b624bf3bc2be8db232911d62e6858eed27` bestand sein SonarQube-Cloud-
Quality-Gate, aber Check-Run `97347899010` meldete weiterhin `21 New issues`.
Dasselbe veröffentlichte Ergebnis meldete explizit null akzeptierte Issues,
null Security-Hotspots sowie `0.0%` New-Code-Coverage und -Duplikation. Die
nicht-null Issue-Anzahl erfüllt den verlangten Nullzustand nicht und wird lokal
über `FND-SONAR-0054`, `FND-SONAR-0056` und `FND-SONAR-0057` verfolgt.

Dieser enge Parent-only-Successor refaktoriert nur die gemeldeten
Wartbarkeitsoberflächen: Der gemeinsame Summary-Renderer zentralisiert
wiederholte sichere Labels und trennt das Detail-Rendering; der CRS/no-MRTS-
Normalizer trennt Source-Pin-, Runner-Evidence-, Host-Fact-, Record- und
Writer-Verantwortlichkeiten und behält die strikte Apache-/HAProxy-
`runtime-observation.json`-Validierung bei; die fokussierten Renderer-Tests
verwenden direkte Assertions und vorab berechnete Exception-Eingaben. Er
unterdrückt keine Sonar-Regel, markiert keinen False Positive, ändert kein
Quality Gate, keinen Threshold, keine Exclusion, keinen Action-Pin, keine
Workflow-Permission, keine Concurrency-Regel, keinen Framework-/MRTS-Gitlink,
keine NGINX-Grenze und keinen HAProxy-Raw-Artifact-Ausschluss.

Der aktuelle lokale Successor bestand `py_compile` für alle drei Lifecycle-
Helper sowie die fokussierten Summary-, Runtime- und Workflow-Verträge mit
`102` Tests. Ein neuer normaler Push und eine SonarQube-Cloud-Analyse des
exakten Successors bleiben erforderlich, bevor ein Null-Issue-Claim erfolgt.
PR #279 bleibt OPEN und Draft: Keine Ready-Umstellung, kein Merge, Auto-Merge,
Rebase, Force-Push oder Master-Integration ist autorisiert.

## Zweites Follow-up vom 2026-08-24: beobachteter Sonar-Successor mit zwei Issues

Der exakte Successor-Head
`69d01d1b1dff6494f05b50789e2190dd1eded6e1` bestand sein SonarQube-Cloud-
Quality-Gate im Check-Run `97358433854`, meldete aber weiterhin
`2 New issues`. Dasselbe exakte Ergebnis meldete null akzeptierte Issues,
null Security-Hotspots sowie `0.0%` New-Code-Coverage und -Duplikation. Der
verlangte vollständige Nullzustand bleibt damit unbestätigt.

Die zwei verbleibenden Wartbarkeitsannotationen werden ohne Suppression
bearbeitet: Der Summary-Reader fängt nun die eine umfassende
`ValueError`-Klasse, und der strikte Apache-/HAProxy-Manifest-Validator ist
in begrenzte Observation-, Request-, Korrelations- und Semantikprüfungen
geteilt. Die Aufteilung behält die exakte Run-/Connector-/Mode-Identität, drei
verschiedene Request-/Transaction-IDs, kanonische Request-Pfade, CRS-
Trigger-Regel, Deny-Intervention und die beobachtete `949110`-Anforderung
bei. Ein Unit-only-Positivvertrag prüft nun vollständige strikte Apache- und
HAProxy-Eingaben; er behauptet nicht, dass einer der echten Host-Harnesses den
fehlenden strukturierten Producer bereitstellt.

Der aktuelle lokale Successor bestand `py_compile`, `git diff --check` und
die fokussierten Summary-, Runtime- und Workflow-Verträge mit `103` Tests.
Ein normaler Follow-up-Push und die SonarQube-Cloud-Analyse des exakten neuen
Successors bleiben erforderlich, bevor ein Null-Issue-Claim erfolgt. PR #279
bleibt OPEN und Draft, ohne Ready-Umstellung, Merge, Auto-Merge, Rebase,
Force-Push oder Master-Integration.
