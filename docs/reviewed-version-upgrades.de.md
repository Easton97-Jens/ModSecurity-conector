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
