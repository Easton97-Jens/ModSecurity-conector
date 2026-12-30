# Projekt-Versionspins

**Sprache:** [English](version-pins.md) | Deutsch

## Kanonische Parent-Konfiguration

Gewöhnliche Parent-Revisions- und Toolchain-Auswahl wird in
[`ci/tooling/project-versions.lock.json`](../../ci/tooling/project-versions.lock.json)
gepflegt. Das Lock im Merge-Arbeitsbaum hat derzeit fünf Felder. Der strikte
Parser lässt auch authentisierte historische Vier-Feld-Locks zu und prüft
`go_version`, falls vorhanden. Vor einer Revisionsaussage jedes ausgewählte
Feld prüfen:

| Schlüssel | Bedeutung |
| --- | --- |
| `schema_version` | Ganzzahliger Schema-Bezeichner |
| `framework_sha` | Exakte gewöhnliche Framework-Revision |
| `mrts_sha` | Exakte verschachtelte MRTS-Revision |
| `python_version` | Stabile Python-3.15-Patch-Toolchain |
| `go_version` | Stabile Go-Patch-Toolchain für verbleibende Go-Integrationen |

Die ausgewählten Werte werden direkt aus dem verlinkten JSON-Datensatz gelesen;
diese Referenz pflegt keine weitere Kopie davon.
[`.python-version`](../../.python-version) ist eine generierte Ansicht für
Setup-Actions und bestehende Consumer. Sie wird nicht als unabhängige
Konfiguration gepflegt.

## Rust-Toolchain und libModSecurity

Der Rust-Workspace hält seine Pins neben dem Code:

| Pin | Wo | Bedeutung |
| --- | --- | --- |
| Minimale unterstützte Rust-Version 1.90 | `rust-version` in der Root-[`Cargo.toml`](../../Cargo.toml) und `channel` in [`rust-toolchain.toml`](../../rust-toolchain.toml) | Der Workflow `test-rust` läuft mit dieser und der aktuellen Stable-Toolchain |
| Crate-Abhängigkeiten | [`Cargo.lock`](../../Cargo.lock) | Exakte Versionen und Prüfsummen; Builds nutzen `--locked`. Dependabot schlägt Updates vor |
| Gewähltes libModSecurity v3.0.19 | `LIBMODSECURITY_VERSION` und `LIBMODSECURITY_SHA256` in [`test-rust.yml`](../../.github/workflows/test-rust.yml) | Die CI baut das prüfsummengeprüfte Release-Archiv |
| Minimale libModSecurity-API v3.0.18 | `MINIMUM_VERSION` in [`modsecurity-rs/build.rs`](../../modsecurity-rs/build.rs) | Das Build-Skript lehnt ältere Header ab; das Minimum wählt nicht das CI-Release |

Das gewählte Framework-SDK getrennt aus dessen Quellen lesen. Historische
Framework- und Host-Ergebnisse qualifizieren nicht den gemergten Rust-Head.
Lock und generierte `.python-version` im Merge-Arbeitsbaum wählen nun Python
3.15.3; Prüfungen der exakten committeten Provenienz und CI stehen noch aus.

## Revisionsprovenienz

Der gewöhnliche Workflow-Reader validiert begrenztes, ausschließlich als Daten
behandeltes JSON und weist doppelte/unbekannte Schlüssel, ungültige oder
Nicht-ASCII-Werte und symlinkbasierte Eingaben zurück. Er verlangt unabhängig,
dass die Lock-Bytes dem regulären Git-Blob des exakten Parent-Commits entsprechen,
der Framework-Gitlink des Parents zu `framework_sha` passt und der MRTS-Gitlink
des Frameworks zu `mrts_sha` passt. Initialisierte, unabhängige Framework-/MRTS-
Repositorys müssen genau diese materialisierten HEADs besitzen. Git-Replacement-
Objekte sind bei Provenienzprüfungen deaktiviert. Die Änderung eines Lock-Felds
allein kann keinen widersprüchlichen Gitlink oder Checkout überschreiben.

Die gewöhnliche Calleransicht ist eine getrennte `framework-inline-caller`-Projektion
in `ci/tools/sync-framework-component-versions.py`. Sie liest ausschließlich den
festen regulären kanonischen Callerblob aus dem exakten ausgewählten Framework-
Gitcommit und verlangt dessen geprüften Quell-SHA-256. Die Erzeugung ändert
`workflow_call` in `workflow_dispatch` und ergänzt Herkunftskommentare; fünf Jobs,
geschütztes Tupel, Rechte und Admission-Gates behalten ihre originalen Bytes.
Der Synchronisierer rekonstruiert die vorherige Projektion vor seinem gewöhnlichen
transaktionalen Update. Ausschließlich der exakte historische delegierte Wrapper
ist für die einmalige Migration zugelassen. Eine isolierte Prüfung kann mit
`--framework-object-root` ein bestehendes nur lesend verwendetes Framework-
Objektrepository wählen; Kandidaten-Python wird nie ausgeführt. Diese
Ansichtskorrektur autorisiert keinen geschützten Dispatch und belegt kein Runtime-PASS.

## Zuständigkeit für Komponenten und Sicherheitswerkzeuge

Komponentenversionen, offizielle Quell-URLs, Prüfsummen und genehmigte Release-
Tupel bleiben kanonisch in der
[`ci/lib/common.sh`](../../modules/ModSecurity-test-Framework/ci/lib/common.sh)
des ausgewählten Frameworks. Die Parent-Lockdatei wählt diese vollständige
unveränderliche Framework-Quelle aus; sie kopiert nicht jede Komponentendefinition
in eine zweite Autorität. Framework-Komponentenupdates gehören zu diesem
Repository. Der geprüfte Parent-Submodul-Updater wählt anschließend den neuen
Framework-Gitlink samt Lock und synchronisiert seine expliziten Parent-
Projektionen. Keine MRTS-Quelländerung folgt implizit.

Action-Pins und Release-/Digest-Einträge für Sicherheitswerkzeuge bleiben in der
getrennten
[`ci/tooling/security-tools.lock.yml`](../../ci/tooling/security-tools.lock.yml)
unter ihrem eingeschränkten Workflow-/Tool-Updater. Dedizierte geschützte Release-
Verträge behalten ihre eigene Review-Grenze. Die Zentralisierung gewöhnlicher
Auswahl vereint diese Autoritäten nicht und erweitert keine Publisher-
Schreibberechtigungen.

## Aktualisieren und prüfen

Nach einer autorisierten Toolchain-Auswahländerung in der JSON-Lockdatei werden
ihre Ansicht mit den Repository-eigenen Zielen neu erzeugt und geprüft:

```sh
make sync-project-versions
make check-project-versions
```

Diese autorisierten nativen Befehle direkt ausführen. `ci/tools/sync-project-versions.py --sync` und `--check`
implementieren diese Ziele. `--check` meldet Drift und scheitert, statt ihn still
zu reparieren. Die exakte committete Revisionsprovenienz ist eine eigene Prüfung:
Der gewöhnliche Workflow-Reader führt nach dem Materialisieren der ausgewählten
Repositorys
`ci/tools/read-framework-revisions.py --parent-sha <exact-parent-sha>` aus.

Der Python-Updater ändert nur sein eigenes Lock-Feld und die zugehörige
Ansicht; er erhält bestehende Metadaten-, monotone Versions- und
Veröffentlichungsschutzbedingungen. Publisher-Schutzbedingungen prüfen
den Feldumfang der zentralen Lockdatei für bestehende Branches und neue
Kandidaten. Der Framework-Updater ändert die genehmigte gewöhnliche Framework-
Auswahl und ihre registrierten Projektionen und erhält Toolchain-/MRTS-Felder.
Das Workflow-Zielregister muss vor dem nächsten Pin-Wechsel mit der Rust-CI-
Oberfläche abgeglichen werden; entfernte C-era-Workflows dürfen nicht still
übersprungen werden.

Writer teilen einen `flock` auf dem Verzeichnis `ci/tooling`, prüfen Dateiidentität
und Inhalt vor dem Ersetzen und erfassen Ersetzungen vor dem Directory-fsync,
damit sie einen betrieblichen Fehler sicher zurückrollen können. Rollback erhält
unabhängige gleichzeitige Änderungen. Einzelne Dateiersetzungen machen eine
Transaktion über mehrere Dateien nicht crash-atomar; ein Crash kann erkennbaren
Ansichtsdrift hinterlassen. Vor der Veröffentlichung die Prüfungen wiederholen
und ausschließlich Task-eigenen Drift reparieren.

## Evidence-Grenzen

Eine synchronisierte Ansicht, Provenienzprüfung oder bestandene Unit-Prüfung
belegt ihre eigene Ebene. Echte Connector-Runtime-Ergebnisse müssen
an den ausgelieferten exakten Head gebunden sein. Framework-, Parent- und MRTS-
Auslieferung bleiben getrennt; eine Parent-Revisionsänderung mergt niemals
einen Framework-PR.
