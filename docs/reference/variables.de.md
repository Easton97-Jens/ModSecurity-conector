# Variablen

**Sprache:** [English](variables.md) | Deutsch

Diese Seite listet die Variablen, die die aktuellen Build-, Test- und
Wartungs-Einstiegspunkte lesen. Setzen Sie sie in der Umgebung oder auf der
`make`-Kommandozeile, zum Beispiel `make test-rust OUTPUT_ROOT=/srv/work`.
Variablen der früheren C-Connectoren sind mit ihnen entfallen; sie stehen in
der Git-Historie (letzter vollständiger C-Stand `f6804b6f`).

## Rust-Workspace

Gelesen von `make test-rust` (`ci/tools/run-rust-tests.sh`) und vom
Build-Skript von `modsecurity-rs`.

| Variable | Bedeutung | Standard und Format |
| --- | --- | --- |
| `OUTPUT_ROOT` | Wurzel für die Cargo-Build-Ausgabe: darunter `rust-target` und `rust-target-mock` | `RUNNER_TEMP`; muss ein absolutes, vorhandenes Verzeichnis außerhalb des Checkouts sein |
| `MODE` | Welcher Teil der Prüfungen läuft | `all` (Standard), `engine` oder `mock` |
| `CLIPPY` | Ob clippy läuft | `auto` (Standard: läuft, wenn installiert, sonst als übersprungen gemeldet), `require` (Fehler, wenn es fehlt) oder `off` |
| `MODSECURITY_INCLUDE_DIR` | Verzeichnis mit den libModSecurity-Headern | Ungesetzt: `pkg-config`, dann die Systemverzeichnisse. Die Header müssen v3.0.18 oder neuer sein |
| `MODSECURITY_LIB_DIR` | Verzeichnis mit `libmodsecurity.so` | Ungesetzt: `pkg-config`, dann die Systemverzeichnisse |
| `PKG_CONFIG_PATH` | Suchpfad für `modsecurity.pc` | Normales `pkg-config`-Verhalten |
| `LD_LIBRARY_PATH` | Lässt die Test-Binaries zur Laufzeit eine libModSecurity außerhalb der Systemverzeichnisse finden | Nur für einen Nicht-System-Build nötig, meist dasselbe Verzeichnis wie `MODSECURITY_LIB_DIR` |
| `RUSTUP_TOOLCHAIN` | Überschreibt die Toolchain aus `rust-toolchain.toml` (MSRV 1.88) | Die CI setzt `stable` für den Stable-Job |

`run-rust-tests.sh` setzt `CARGO_TARGET_DIR` selbst aus `OUTPUT_ROOT`.

## Python-Umgebung und Security-Tools

Gelesen vom Root-`Makefile`.

| Variable | Bedeutung | Standard und Format |
| --- | --- | --- |
| `PYTHON` | Interpreter für die an das Framework delegierten Targets | Lokal das verwaltete `.venv/bin/python`; in der CI der Interpreter, den der Workflow installiert |
| `PYTHON_ENV_AUTO` | Verwaltetes `.venv` bei Bedarf bereitstellen | `1` lokal, `0` in der CI |
| `PYTHON_ENV_ROOT` | Ablage für die verwalteten Python-Umgebungen | Absolutes Verzeichnis außerhalb des Checkouts. Leer: Die Parent-Umgebung ist `.venv` im Checkout; `make python-env-framework` verlangt sie |
| `PYTHON_BASE` | Basis-Interpreter, der die verwaltete Umgebung anlegt | `python3` |
| `SECURITY_TOOLS_AUTO` | Gesperrte Security-Tools vor einem delegierten Target installieren | `1` lokal, `0` in der CI |
| `RUNNER_TEMP` | Laufprivates Verzeichnis; die Security-Tools landen in `$RUNNER_TEMP/security-tools` | Von GitHub Actions gesetzt; für lokale Läufe ausdrücklich setzen |

## Delegation an das Framework

Jedes Target, das das Root-`Makefile` nicht selbst definiert, wird an das
gepinnte Framework (`connector_suite/connector.mk`) delegiert.

| Variable | Bedeutung | Standard und Format |
| --- | --- | --- |
| `CONNECTOR_ROOT` | An das Framework übergebener Parent-Checkout | Verzeichnis des Root-`Makefile` |
| `CONNECTOR_REVISION` | An das Framework übergebene Parent-Revision | `git rev-parse HEAD` |
| `FRAMEWORK_ROOT` | Framework-Checkout | `modules/ModSecurity-test-Framework` |
| `CONNECTOR_TEST_PROFILE` | An das Framework übergebenes Testprofil | `h1` |
| `CONNECTOR_TEST_OUTPUT_ROOT` | An das Framework übergebene Ausgabewurzel | `RUNNER_TEMP`, sonst `TMP_ROOT` |

## Verwandte Referenzen

- [Build-Anleitung](../build/README.de.md)
- [Tests und Nachweise](../testing-and-evidence.de.md)
- [Versions-Pins](version-pins.de.md)
