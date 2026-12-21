# Build-Dokumentation

**Sprache:** [English](README.md) | Deutsch

Diese Seite erklärt, wie der Rust-Workspace gegen libModSecurity gebaut und
geprüft wird. Ein Build- oder Testergebnis belegt nur seine eigene Ebene; es
ist kein Laufzeitnachweis für einen Host-Connector. Die Build-Anleitungen der
früheren C/Go-Connectoren sind mit ihnen entfallen; sie stehen in der
Git-Historie (letzter vollständiger C-Stand `f6804b6f`).

## Voraussetzungen

| Eingabe | Version | Hinweise |
| --- | --- | --- |
| Rust-Toolchain | 1.88 (MSRV) oder neuer, mit `rustfmt` und `clippy` | `rustup` übernimmt [`rust-toolchain.toml`](../../rust-toolchain.toml) automatisch |
| C-Toolchain und `pkg-config` | jede aktuelle | Für das Linken gegen libModSecurity nötig |
| libModSecurity | v3.0.18 oder neuer | Das Build-Skript von `modsecurity-rs` lehnt ältere Header ab |

Die [Referenz der Versions-Pins](../reference/version-pins.de.md) nennt, wo
jeder Pin steht.

## libModSecurity v3.0.18 bauen

Der Workflow `test-rust` baut das Release-Archiv so; ein lokaler Build folgt
denselben Schritten. Wählen Sie ein Präfix außerhalb des Checkouts.

~~~sh
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libpcre2-dev libyajl-dev libxml2-dev libcurl4-openssl-dev \
  libmaxminddb-dev libfuzzy-dev
version=3.0.18
sha256=971e764a456c5b8da431026cfc7bd879d972e25d446e199920722433bdf3f920
root=/srv/modsecurity-work/libmodsecurity
mkdir -p "$root/src"
curl --fail --location --proto '=https' --tlsv1.2 \
  --output "$root/modsecurity-v$version.tar.gz" \
  "https://github.com/owasp-modsecurity/ModSecurity/releases/download/v$version/modsecurity-v$version.tar.gz"
printf '%s  %s\n' "$sha256" "$root/modsecurity-v$version.tar.gz" | sha256sum --check --strict
tar -xzf "$root/modsecurity-v$version.tar.gz" -C "$root/src"
cd "$root/src/modsecurity-v$version"
./configure --prefix="$root/prefix" --disable-doxygen-doc --disable-examples --without-lua
make -j"$(nproc)"
make install
~~~

Prüfen Sie die Prüfsumme immer vor dem Entpacken. `/srv/modsecurity-work` ist
ein Beispielpfad, kein Repository-Standard.

## Workspace bauen und testen

Richten Sie den Build auf das libModSecurity-Präfix aus und starten Sie das
Repository-Target:

~~~sh
export MODSECURITY_INCLUDE_DIR="$root/prefix/include"
export MODSECURITY_LIB_DIR="$root/prefix/lib"
export LD_LIBRARY_PATH="$root/prefix/lib"
make test-rust OUTPUT_ROOT=/srv/modsecurity-work/out
~~~

`make test-rust` führt nacheinander aus: die rustfmt-Prüfung,
`cargo test --workspace` mit dem libModSecurity-Backend, `cargo doc` mit
Warnungen als Fehler, clippy mit Warnungen als Fehler und die Tests von
`modsecurity-rs` mit dem reinen Rust-Mock-Backend. `MODE=engine` oder
`MODE=mock` führt nur eine Hälfte aus; `CLIPPY=require` schlägt fehl, wenn
clippy fehlt. Alle Variablen beschreibt die
[Variablenreferenz](../reference/variables.de.md).

Cargo lässt sich auch direkt aufrufen; seine Ausgabe bleibt außerhalb des
Checkouts:

~~~sh
export CARGO_TARGET_DIR=/srv/modsecurity-work/out/rust-target
cargo build --workspace --all-targets --locked
cargo test --workspace --locked
cargo test -p modsecurity-rs --no-default-features --features mock --locked
~~~

Der letzte Befehl braucht keine libModSecurity: Er testet die Anbindung mit
ihrem Mock-Backend.

## Exit-Codes

| Code | Bedeutung |
| --- | --- |
| `0` | Das Target hat seine Prüfungen abgeschlossen |
| `1` | Eine Prüfung ist fehlgeschlagen, oder eine Eingabe wie `OUTPUT_ROOT` ist ungültig |
| `77` | `BLOCKED`: Eine Voraussetzung fehlt, zum Beispiel `cargo`, `rustfmt` oder clippy bei `CLIPPY=require` |

## Python für CI-Werkzeuge

Die Python-Werkzeuge des Parent (Versions-Updater, Workflow-Pin- und
Submodul-Werkzeuge) laufen mit dem exakten Interpreter aus
[`.python-version`](../../.python-version), einer generierten Ansicht von
`python_version` in
[`ci/tooling/project-versions.lock.json`](../../ci/tooling/project-versions.lock.json).
Workflow-Jobs, die Python ausführen, installieren ihn mit
`actions/setup-python` und `python-version-file: .python-version`; das
Versionsliteral steht nicht noch einmal im Workflow-YAML. Der Workflow
`update-python-version` schlägt ein neues stabiles Patch-Release vor. Lokal
stellt `make python-env` ein passendes `.venv` bereit; die Tool-Locks
beschreibt das [CI-Security-Tooling](../security/ci-security-tooling.de.md).

Das gepinnte Framework prüft diesen Vertrag gegen ein geschlossenes
Job-Inventar, das noch die entfernten C/Go-Workflows auflistet. Dieses
Inventar zu aktualisieren ist Framework-Arbeit.

## Fehlersuche

| Meldung | Ursache und Abhilfe |
| --- | --- |
| `libModSecurity headers not found` | `MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR` auf das Präfix eines v3.0.18-Builds setzen oder `modsecurity.pc` über `PKG_CONFIG_PATH` sichtbar machen |
| `declares MODSECURITY_VERSION_NUM …; modsecurity-rs requires libModSecurity >= 3.0.18` | Die Header gehören zu einem älteren Release; v3.0.18 bauen |
| `MODSECURITY_LIB_DIR=… does not contain libmodsecurity.so` | Die Variable auf das `lib`-Verzeichnis des Präfixes setzen |
| Test-Binary scheitert mit `libmodsecurity.so.3: cannot open shared object file` | Das `lib`-Verzeichnis zu `LD_LIBRARY_PATH` hinzufügen |
| `OUTPUT_ROOT must be outside the checkout` | Ein Ausgabeverzeichnis außerhalb des Repositorys wählen |
| `SKIPPED: clippy is not installed` | clippy installieren (`rustup component add clippy`) oder das Überspringen lokal hinnehmen; die CI nutzt `CLIPPY=require` |
