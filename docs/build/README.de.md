# Build-Dokumentation

**Sprache:** [English](README.md) | Deutsch

Diese Seite erklärt, wie der Rust-Workspace gegen libModSecurity gebaut und
geprüft wird. Ein Build- oder Testergebnis belegt nur seine eigene Ebene; es
ist kein Laufzeitnachweis für einen Host-Connector. Erhaltene C-/Go-Bauanleitungen
sind Referenzeingaben; aktuelle Rust-Targets und gewählte Release-Verträge
bestimmen diesen Build.

## Voraussetzungen

| Eingabe | Version | Hinweise |
| --- | --- | --- |
| Rust-Toolchain | 1.90 (MSRV) oder neuer, mit `rustfmt` und `clippy` | `rustup` übernimmt [`rust-toolchain.toml`](../../rust-toolchain.toml) automatisch |
| C-Toolchain und `pkg-config` | jede aktuelle | Für das Linken gegen libModSecurity nötig |
| libModSecurity | gewählt v3.0.19; minimale API v3.0.18 | Der [`test-rust`-Workflow](../../.github/workflows/test-rust.yml) pinnt das geprüfte Release; `modsecurity-rs` lehnt ältere Header ab |

Die [Referenz der Versions-Pins](../reference/version-pins.de.md) nennt, wo
jeder Pin steht.

## Gewähltes libModSecurity v3.0.19 bauen

Der Workflow `test-rust` baut das Release-Archiv so; ein lokaler Build folgt
denselben Schritten. Wählen Sie ein Präfix außerhalb des Checkouts.

~~~sh
sudo apt-get install --no-install-recommends build-essential pkg-config \
  libpcre2-dev libyajl-dev libxml2-dev libcurl4-openssl-dev \
  libmaxminddb-dev libfuzzy-dev libclang-dev libssl-dev zlib1g-dev apache2-dev
version=3.0.19
sha256=4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81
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

Lock und generierte Ansicht im Merge-Arbeitsbaum wählen nun Python 3.15.3.
Ihre exakte committete Provenienz, den Interpreter und das Framework-Job-
Inventar prüfen, bevor ein Python-Ergebnis als aktueller Nachweis dient.

## Fehlersuche

| Meldung | Ursache und Abhilfe |
| --- | --- |
| `libModSecurity headers not found` | `MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR` auf das gewählte v3.0.19-Präfix setzen oder `modsecurity.pc` über `PKG_CONFIG_PATH` sichtbar machen |
| `declares MODSECURITY_VERSION_NUM …; modsecurity-rs requires libModSecurity >= 3.0.18` | Die Header liegen unter dem API-Minimum; für diesen Workflow das gewählte v3.0.19-Release verwenden |
| `MODSECURITY_LIB_DIR=… does not contain libmodsecurity.so` | Die Variable auf das `lib`-Verzeichnis des Präfixes setzen |
| Test-Binary scheitert mit `libmodsecurity.so.3: cannot open shared object file` | Das `lib`-Verzeichnis zu `LD_LIBRARY_PATH` hinzufügen |
| `OUTPUT_ROOT must be outside the checkout` | Ein Ausgabeverzeichnis außerhalb des Repositorys wählen |
| `SKIPPED: clippy is not installed` | clippy installieren (`rustup component add clippy`) oder das Überspringen lokal hinnehmen; die CI nutzt `CLIPPY=require` |
