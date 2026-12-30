# Geprüfte Versionswechsel

**Sprache:** [English](reviewed-version-upgrades.md) | Deutsch

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

## Aktuelle Versionsquellen und Freigabe

Der Rust-Workspace bezieht seine minimale Compilerversion aus `Cargo.toml` und
`rust-toolchain.toml`, Crate-Versionen und Prüfsummen aus `Cargo.lock` und das
gewählte offizielle libModSecurity-Release aus `.github/workflows/test-rust.yml`.
Die aktuellen Quellen wählen Rust 1.90 und libModSecurity 3.0.19;
`modsecurity-rs` prüft zusätzlich seine eigene minimale kompatible API-Version.
Die Parent-Datei `ci/tooling/project-versions.lock.json` bindet Framework,
MRTS, Python und die eingehende Go-Auswahl. Vor einer Aussage über gewählte
Revisionen das tatsächlich gemergte Lock und passende Gitlinks lesen.
Framework-Komponentenidentitäten gehören weiterhin zu ihren geprüften
Quellaufzeichnungen; übereinstimmende Angaben sind keine Release-Abnahme.

Die eingehende `rust`-Basis wählt Go 1.27.5 und für den bisherigen HAProxy-
Overlay 3.2.28. Der Rust-HAProxy-Pfad dokumentiert noch eine ältere Overlay-
Auswahl. Den neueren Host-Vertrag mit Quell-, Build- und Laufzeitprüfungen
prüfen und portieren; der Versionswechsel des alten Pfads beweist keine Rust-
Kompatibilität. Eingehende Request-Hold-, Phase-Release- und NGINX-Upstream-
Änderungen brauchen ebenfalls ausdrückliche Rust-Implementierung oder begrenzte
Nachweise. Die vollständige Profilabnahme bleibt offen. Das Lock und die
generierte Ansicht im Merge-Arbeitsbaum wählen nun Python 3.15.3; Prüfungen
der exakten committeten Provenienz und CI stehen noch aus.

## Ein Release ändern und prüfen

Offizielles Repository, Tag, exakten Commit, Archivprüfsumme, API/ABI und
Host-Vertrag gemeinsam prüfen. Release-Änderungen und generierte Compiler-
Anleitungen über ihre zuständigen Quellen und Generatoren pflegen;
`scripts/generate_compiler_guides.py` erzeugt die zugehörigen Markdown-Dateien.
Unabhängige NGINX- und Framework-Freigabegrenzen erhalten. Ein Submodul-
Updater darf einen Draft-PR vorschlagen, aber weder automatisch mergen noch
Laufzeitabnahme behaupten.

Aktuelles Rust-Workspace-Ziel (`make test-rust`), relevante Connector-Builds und
fokussierte Tests, Quell-/Lock-Provenienz sowie echte Host-Prüfungen für jedes
betroffene Profil ausführen. Befehl, genaue Quelle und Artefakt, Exitstatus
und übersprungene Fähigkeit festhalten. Das entfernte C-era-Werkzeug
`ci/tools/check-reviewed-version-handoff.py` ist kein ausführbares Rust-
Workspace-Gate. Das erhaltene `ci/tools/read-framework-revisions.py` benötigt
einen exakten committeten Parent-SHA und passende materialisierte Framework-/
MRTS-Revisionen. CI am finalen PR-Head zurücklesen. Ein sauberer Build oder
Dateisystemtest beweist weder natives WAF-Verhalten noch Kompatibilität einer
künftigen Version.

Privilegierte Namespace-Tests nutzen einen aufgelösten Interpreter aus der
bestehenden Jail-Laufzeitliste. Ein aufgelöster Virtualenv-Alias autorisiert
weder das Einhängen seines schreibbaren Elternverzeichnisses noch eine Lockerung
der Isolation. Die alten quellgebundenen Ergebnisse behalten unten ihren
ursprünglichen Umfang; sie qualifizieren nicht den gemergten Head.

## NGINX-Kompatibilitätsstand, 2026-12-24 (historisches Quellpaar)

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
