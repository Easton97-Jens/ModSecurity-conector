# Geprüfte Versionswechsel

**Sprache:** [English](reviewed-version-upgrades.md) | Deutsch

## Zuständigkeit und Freigabe

Die Framework-Datei `ci/lib/common.sh` definiert die geprüften Upstream-Identitäten. Die Parent-Verbraucher müssen dazu passen; Konsistenz ist jedoch keine Freigabe einer neuen Version. NGINX bleibt außerhalb der generischen Liste veränderlicher Quellfelder; das exakte ModSecurity-v3-Tupel aus Repository, Tag und Commit ist registriert. Der Parent-Submodul-Updater wird manuell gestartet und vergleicht Candidates nicht mehr mit einem festen Shell-Strukturhash. Er erstellt einen Draft-PR, niemals einen automatischen Merge. Vor Annahme des PR müssen der vollständige Framework-Diff und Runtime-Checks geprüft werden; ein manueller Start ist keine Quellcodefreigabe.

## Frühe Konsistenzprüfung

`ci/tools/check-reviewed-version-handoff.py` liest begrenzte reguläre Dateien als Daten. Geprüft werden die geschlossene Liste von Quell-Datenfeldern, das Framework-NGINX-Release gegen Workflow und Evidence-Writer sowie ModSecurity-v3-Tag und -Commit gegen Anleitungs-Generator, dessen Tests und beide generierten Anleitungen. Netzwerkzugriff, Shell-Auswertung, Quellschreibzugriff und Paketinstallation finden nicht statt. Fehlende, widersprüchliche, unsichere oder symbolisch verlinkte Eingaben werden abgelehnt. Die frühe Quick-Prüfung läuft vor dem aufwendigen Setup; vollständige Kandidaten- und Laufzeitprüfungen bleiben erforderlich.

```sh
python3 ci/tools/check-reviewed-version-handoff.py --repo-root .
python3 -m unittest -v tests.test_reviewed_version_handoff tests.test_runtime_component_cache_identity
```

## Eine Version wechseln

Offizielles Quellrepository, Release-Tag, exakten Commit und gegebenenfalls Archivprüfsumme gemeinsam prüfen. Nach einem separaten Framework-Merge den Parent-Updater auf `master` manuell starten; er validiert den Candidate und schlägt Framework-Referenz und registrierte Parent-Projektionen einschließlich der HAProxy-Runtime-Testwerte in einem Draft-PR vor. Änderungen der NGINX-Übergabe benötigen weiterhin eine atomare, separat geprüfte Parent-Aktualisierung. Generierte Bauanleitungen über `scripts/generate_compiler_guides.py` aktualisieren, nicht deren erzeugtes Markdown direkt bearbeiten. Der unabhängig geschützte NGINX-Broker behält seinen eigenen Review-Pfad. Die geprüfte Quellidentität nicht durch Umgebungsvariablen überschreiben.

## Neubau und Laufzeitabnahme

Die ModSecurity-Cache-Identität enthält tatsächlichen Quellcommit, Submodulstatus, Buildflags, Toolchain und Abhängigkeiten. Die Apache- und NGINX-Connector-Identitäten hängen von der ModSecurity-Buildidentität ab. Regressionen prüfen diese Invalidierungsgrenzen und das erwartete `libmodsecurity.so.3`-Aliaslayout anhand synthetischer Dateien; sie belegen keine binäre ABI-Kompatibilität. Ein echter Wechsel erfordert weiterhin zusammenpassende Header-, Bibliotheks- und Connector-Builds, Upstream-Tests sowie echte Allow-/Block-, Request-/Response-Body-, Callback-, Logging-, Reload- und Shutdown-Prüfungen. Eine zukünftige Hauptversion oder SONAME wird nicht automatisch akzeptiert.

## Nachweise und lokales Python

Exakten Commit, Befehl, Exitstatus und übersprungene Fähigkeiten ehrlich angeben. Privilegierte Namespace-Tests benötigen einen aufgelösten Interpreter innerhalb der bestehenden Jail-Laufzeitliste statt eines externen virtuellen Alias. Die Aliasauflösung erlaubt weder das Einhängen seines schreibbaren Elternverzeichnisses noch eine Abschwächung der Jail. Erfolgreiche Quell- oder Dateisystemtests belegen weder native WAF-Funktion noch Kompatibilität zukünftiger Releases. GitHub-CI und Sonar müssen am finalen PR-Head geprüft werden, bevor der PR als fertig gilt.

## Ausdrückliche aktuelle NGINX-Kompatibilität, 2026-12-24

Frisch geprüfte [offizielle Release-Verfügbarkeit](https://nginx.org/en/download.html)
und exakte GitHub-Release-Assets wählen Mainline1.31.11 und Stable1.30.9 für
zusätzliche taskeigene Stock-Host-Prüfungen. Die am2026-12-09 veröffentlichten
Archive stimmen in Größe/SHA256 überein; sämtliche519/504 ursprünglichen
Quelldateien bleiben nach Configure/Build unverändert. Tatsächliche Host- /
Compiler-/Modul-/Native-SDK-Identitäten und konfigurierte ABI bleiben aufbewahrt.
Rust1.90.0 und Stable1.100.1 bestehen je Release striktes Modul-Clippy, vorhandene
drei Unit-Definitionen und echte H1-Native-Hosttests.

Vier Lanes und unabhängiges1531 prüfen108 HTTP/104 native Transaktionen/492
Originalereignisse am exakten veröffentlichten Paar6272f71b/81c5dce5. Siehe
[Modulmatrix und Archividentitäten](../modsecurity-connectors/nginx/README.de.md#aktuelle-stock-host-matrix-2026-12-24)
sowie bestehenden [Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).
Das native SDK ist gewähltes offizielles libModSecurity3.0.19; Parent-Cargo.lock
und alle160 gewählten Paketidentitäten bleiben gleich. H2/H3, vollständige
C-Parität, Konfigurations-/Fehler-/Langzeitlastabdeckung und Profilabnahme bleiben getrennt.

Kanonisches Framework-Release-Tupel sowie Parent-Gitlink/Revisionsprojektionen
bleiben unverändert. Ausdrückliche Kompatibilitätsbelege liefern Eingang für eine
zukünftige geprüfte Release-Übergabe; sie lösen weder Updater noch Dependency-PR-
Merge aus und ersetzen keinen Quell-/Freigabevertrag geschützter Hosts.

### Nativer NGINX-TLS-HTTP/2-Stand, 2026-12-24

Die neue ausdrückliche Framework-Lane `nginx-rust-native-h2` verwendet die vier
geschützten Stock-Module Mainline1.31.11/Stable1.30.9 nur lesend, mit tatsächlichen
ELF-Erzeugern Rust1.90.0/Stable1.100.1 und nativem SDK3.0.19. Echte1548–1551 und
unabhängige1552 bestehen72 HTTP/68 native Transaktionen/324 Originalereignisse.
Je Lauf18/17/81, zwei anfängliche und zwei Ersatz-Worker mit UID/GID65534; acht
der16 beobachteten Worker führen native Transaktionen aus. Acht verifizierte
TLS1.3-/ALPNh2-Verbindungen liefern acht tatsächliche Strict-/Default-Off-
RST_STREAM-Code2-Frames. Unbeeinträchtigter gleichzeitiger Verkehr, Folgeanfrage
derselben Verbindung nach Strict-Reset, vollständige Safe-Antwort, P1/P2/P3-Deny,
HEAD, deaktivierter Bypass, vier offene Streams, Reload und ungezwungener Exit
samt Ressourcen-/Schlüssel-Cleanup bestehen.

Originale Wire-Belege enthalten Antwort-SHA256/-Länge/-Status und ursprüngliche
Stream-Abschlüsse. Vertrauenswürdige Host-URI-/Verbindungs-/Worker-Einträge ordnen
diese unveränderten Native-IDs, Common-Hashes/-Sequenzen/-Phasen und genau einem
normalen Cleanup zu. Frischer Preflight im tatsächlichen Root-Master-/Worker-/
Pfadkontext, echte DSO-/SDK-Maps, Host-/Compiler-/Artefakt-/Eingabe-Hashes und
Quellenbindung vor/nach Lauf bestehen. Der erste Native1546 führte18 Anfragen
physisch aus, scheiterte aber am abschließenden Query-Join, weil Native Query-
Strings korrekt schwärzt. Fehlbeleg und Kandidatenquellen bleiben erhalten.
Eindeutige synthetische Pfadkomponenten korrigieren die Fixture-Zuordnung;
native Schwärzung und strikte Prüfung bleiben erhalten. Aus dem physischen
Client-Reset wird kein natives Transport-Abbruchereignis abgeleitet.

Parent-Rust bleibtbc36454f mit209 eingefrorenen Quell-/Lock-Dateien und160
ausgewählten Paketen; Framework-Kandidat runtimeef51d8a8 plus ausdrücklich
gehashter gemeinsamer WireClient. Der Helfer ergänzt nur HEAD und ausdrücklichen
Request-Content-Type; Standard-Kodierung bleibt erhalten. Abschließende1553
besteht150 Schutztests in neun CI-Modulen, darunter20 neue H2- und25 bestehende
SDK-Kontrollen; bestehende H2-Helfer1545 bestehen27. Der benannte CI-Schutzschritt
setzt jetzt ON_DEMAND_TESTS=1, damit sein SDK-Loader läuft. Der erste gemeinsame
Legacy-Schutztestimport ohne Parent-Kontext scheiterte1543 und bleibt erhalten;
getrennte Läufe im korrekten Kontext bestehen. Generator1554 erfasst9444
verfügbare Definitionen/741 Quellen, keine9444 ausgeführten WAF-Fälle. Standard80
Selektoren/100 Fälle, alte YAML-Fälle/Regeln/Erwartungen, Release-Tupel, Fallback-
Host, Parent-Framework-Gitlink und MRTS-Pin bleiben erhalten.

Die begrenzte synthetische H2-Fixture belegt weder H3/QUIC, Client-Abbruch/
Upstream-Reset, große/langsame Bodies, allgemeines Streaming/Last/Speicher noch
vollständige Legacy-/C-Differenz-/Konfigurations-/Fehler-/Fuzz-/Mutations-/Versions-
oder Profilabnahme. Der quellenqualifizierte6d570be1/b61835bc-Kandidat bleibt von
späteren Veröffentlichungsständen und deren exakter CI getrennt. Normale
getrennte Framework-/Parent-Veröffentlichung, aktuelle CI und beide gepflegten
PR-Rücklesungen werden gesondert erfasst. Vollständige Abnahme0/10.
