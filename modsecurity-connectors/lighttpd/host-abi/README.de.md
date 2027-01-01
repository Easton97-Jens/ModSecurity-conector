# lighttpd-Rust-Host-ABI — Entwurf

**Sprache:** [English](README.md) | Deutsch

Dieses Verzeichnis enthält den Rust-Entwurf der ausgewählten ABI-2-Hosthooks
für lighttpd. Es ist ein eigenständiger Cargo-Workspace namens
`lighttpd-rust-host-abi-aggregate` mit `staticlib`- und `rlib`-Ausgaben und Rust
1.90 als deklarierter Mindestversion. Es gehört nicht zum Root-Cargo-Workspace.
Die Integration in den normalen Parent-Hostbuilder und einen passenden
Framework-Consumer für Rust-Hosts steht aus. Vorhandene Quellen belegen keinen
erfolgreichen Build, finalen Hostlink oder bestandenen Laufzeitnachweis.

Der [übergeordnete lighttpd-Connector](../README.de.md) stellt das getrennte
`native-patched`-Plugin bereit. Dessen neun native Besitzertests und der finale
Modullink sind eigene Abnahmeschritte; sie sind keine Tests dieses Aggregats.

## SDK- und Generatorvertrag

Die native Implementierung benötigt Linux x86-64, gleiche Cargo-Werte für
`HOST` und `TARGET` sowie ein konfiguriertes lighttpd-**1.4.85**-SDK. Das SDK
muss die externen C-Implementierungsbytes des Releases erhalten und die
gewählten ABI-2-Deklarationen in `http_chunk.h`, `plugin.h`, `plugins.h` und
`request.h` bereitstellen. Unveränderte Stock-Header enthalten diese ABI nicht.
Das erzeugte `config.h` muss `PACKAGE_VERSION` mit `1.4.85` angeben.

| Eingabe | Bedeutung |
| --- | --- |
| `LIGHTTPD_HOST_SOURCE` | Ausgewähltes SDK-Quellverzeichnis mit `src/` und echten ABI-2-Headern. |
| `LIGHTTPD_HOST_BUILD` | Passendes konfiguriertes SDK-Buildverzeichnis mit erzeugtem `config.h`. |
| `LIGHTTPD_HOST_CLANG_ARGS` | Datei mit den gewählten zusätzlichen C-ABI-Argumenten, durch NUL-Bytes getrennt. |
| `LIGHTTPD_HOST_LIBCLANG_FILE` | Exakte gemeinsame libclang-Bibliothek, die die Layoutprüfung erwartet. |
| `LIBCLANG_PATH` | Verzeichnis zur Auswahl derselben gemeinsamen libclang-Bibliothek für bindgen und clang-sys. |

`bindgen` ist auf **0.73.2**, `clang-sys` auf **1.9.1** mit Bibliotheksladen
zur Laufzeit festgelegt. Beide Generatorpfade müssen die ausgewählte echte
libclang laden. `BINDGEN_EXTRA_CLANG_ARGS` wird abgewiesen; zusätzliche
ABI-Argumente gehören in die ausdrücklich gewählte Argumentdatei. `build.rs`
erzeugt `lighttpd.rs`, `layout_assertions.rs` und `c-layouts.json` im
Cargo-`OUT_DIR` aus echten SDK-Deklarationen und 21 ausgewählten Typlayouts.
Handgeschriebene ABI-Prüffiktionen sind keine Buildeingaben.

## SDK-Quelle mit reinen Deklarationsänderungen reproduzieren

Der offline arbeitende [Quellprojektor](tools/project_sdk.py) liest den bestehenden
lighttpd-Versionsvertrag des Parent und prüft den SHA-256 des ausgewählten
Releasearchivs. Er wendet [declarations-only.patch](bindgen/declarations-only.patch)
auf genau `src/http_chunk.h`, `src/plugin.h`, `src/plugins.h` und `src/request.h`
an. Alle anderen Releasedateien und ihre Bytes bleiben erhalten. Die Ausgabe
muss ein frisches absolutes Verzeichnis außerhalb des Checkouts sein; ihr
übergeordnetes Verzeichnis muss bereits existieren.

Mit dem bestehenden Archiv unter dem externen Buildroot:

```sh
python3 modsecurity-connectors/lighttpd/host-abi/tools/project_sdk.py \
  --archive "$BUILD_ROOT/lighttpd-1.4.85.tar.xz" \
  --output "$BUILD_ROOT/lighttpd-abi2-source"
```

Der Befehl schreibt ein JSON-Quellreceipt auf stdout. Es wird außerhalb des
projizierten Quellbaums gespeichert und enthält vollständige Hashlisten der
Release-/Projektionsdateien sowie die vier geänderten Header. Es behauptet
weder Konfiguration noch Build oder Laufzeitausführung. Netzwerkzugriff und
Compileraufrufe gibt es nicht. Elf unveränderte Framework-Verhaltenstests
bestehen nach ihrem ursprünglichen RED; Standardfälle und Selektoren bleiben.
Auch die tatsächliche CLI projiziert alle340Dateien des ausgewählten offiziellen
Archivs; jeder Ausgabehash stimmt mit dem konfigurierten SDK des bestandenen
nativen Bibliotheksbuilds überein. Ein vollständiger Hostproduzent muss die
Quelle weiterhin konfigurieren und passende SDK-Eingaben bereitstellen.

## Features und externe Definitionen

`native-abi2` ist standardmäßig aktiv und aktiviert echte SDK-Bindings,
Layoutprüfungen und native Definitionen. Ohne dieses Feature stellt das Crate
seine reine Rust-Logik bereit; deren Tests nehmen keine native SDK-Integration
ab. `host-splice` muss genau dann aktiviert werden, wenn das gewählte SDK
`HAVE_SPLICE` definiert, auch bei einer leeren CMake-Makrodefinition. Der
vorhandene Const-Prüfung vergleicht das gewählte Feature mit dem aus dem SDK
abgeleiteten Flag und weist eine Abweichung bereits beim Kompilieren ab.

[providers.json](providers.json) erfasst 33 Rust-Exporte und 23 Rust-
Ersetzungsstellen. Die sechs getrennten ursprünglichen Hilfsdelegaten sind
`h1_check_expect_100`, `h1_chunked`, `h1_read_body_unknown`,
`gw_connection_close`, `gw_authorizer_ok` und `gw_recv_response_error`.
Ihre `__ltt_c_`-Aliasse müssen auf unveränderte externe C-Implementierungen
in frisch gebauten Objekten zeigen. Weitere ursprüngliche Delegatenreferenzen
bleiben ebenfalls echte Linkvoraussetzungen. Dieses Verzeichnis liefert
keinen C-Implementierungsshim.

Für den Hostbuild fehlen weiterhin exakte Definitions-/Aufrufkantennachweise
aller ausgewählten Stellen, geprüfte Delegatenaliase, das echte Rust-Archiv
und die vollständige finale Verknüpfung. Builtins und dynamische Module müssen
dieselben SDK-Deklarationen und dieselbe Plugin-ABI-/Versionsidentität nutzen.
Kompilierung oder erzeugte Layoutdaten allein beweisen nicht, dass der finale
Host tatsächlich die Rust-Implementierung aufruft.

## Beobachtetes Buildergebnis

Der Produktcode-Snapshot besteht normale Offline-Cargo-Builds mit **Rust
1.100.1** gegen das konfigurierte ABI-2-SDK: **33/33 reine** und **36/36 native**
Tests bestehen, ohne Fehler, ignorierte oder gefilterte Fälle. Das sind **36
eindeutige eigene Definitionen**, davon 33 in beiden Feature-Auswahlen. Alle
21 tatsächlichen SDK-Typlayouts ergeben kompilierte Rust-Const-Assertions;
bindgen erzeugt keine zusätzlichen Laufzeit-Layouttests. Das echte statische
Archiv definiert alle 33 benötigten Rust-Exporte genau einmal. Der bestehende
Dateibereichstest deckte zuerst eine negative Restlänge hinter EOF auf; seine
unveränderten Assertions bestehen jetzt.

Der versionierte Komponenten-Lockstand wurde durch Cargo aus den vorhandenen
Paketidentitäten des Parent-Locks erzeugt; er führt kein Update eines
Drittanbieterpakets ein. Rust 1.90 bleibt die deklarierte Mindestversion und
benötigt seinen getrennten beobachteten Lauf. Der korrigierte Produktstand
besteht zusätzlich Clippy aller Targets mit `-D warnings` sowie erneut alle
33 reinen und 36 nativen Tests gegen dasselbe SDK. Normale Parent-Hostintegration,
finale Definitionsverknüpfung und echte Laufzeitabnahme bleiben eigene Prüfungen.

## Verbleibende Abnahmeschritte

- Normalen Parent-SDK-/Objekt-/Linkproduzenten und den getrennt typisierten
  Framework-Consumer für Rust-Host-Buildnachweise fertigstellen.
- Die bestandenen Ergebnisse der 33 reinen und 36 nativen Tests sowie den
  echten Nachweis der 21 Typlayouts und das bestandene strenge Linting erhalten.
  Rust 1.90 fertigstellen und die beobachtete Abweisung unpassender SDK-/Feature-Auswahlen
  erhalten. Kompilierungs- und Linkfehler bleiben Fehler.
- Die neun nativen Besitzertests des Parent-Plugins und dessen echte
  Definitions-/Modulverknüpfung gegen dasselbe SDK fertigstellen.
- Originalfälle und echte Hostphasen-/Lebenszyklus-/Cleanup-Prüfungen auf den
  erforderlichen Toolchains ausführen. Host- und vollständige Profilabnahme
  bleiben offen.

Die Herkunftsangaben der von lighttpd abgeleiteten Quellen bleiben in
[LICENSE.lighttpd](LICENSE.lighttpd) erhalten; das Paket deklariert
`Apache-2.0 AND BSD-3-Clause`.
