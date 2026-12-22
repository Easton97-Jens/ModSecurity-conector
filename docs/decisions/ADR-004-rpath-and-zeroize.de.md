# ADR-004: SDK-Laufzeitpfade (R6) und sichere Speicherlöschung

**Sprache:** [English](ADR-004-rpath-and-zeroize.md) | Deutsch

## ID

ADR-004

## Status

accepted; am 2026-12-22 anhand der Implementierung korrigiert

## Date

2026-12-22

## Context

Die FFI benötigt libModSecurity 3.0.18 oder neuer. Eine installierte Bibliothek
mit demselben SONAME kann älter als das Build-SDK sein. Linken belegt nicht,
welche Bibliothek die finale ausführbare Datei lädt.

Die frühere Entscheidung behauptete fälschlich, `rustc-link-arg`-Direktiven
aus Abhängigkeiten würden finale Connector-Artefakte erreichen. Sie widersprach
außerdem `memory.rs`, das bereits die sichere `zeroize`-API verwendet.

## Entscheidung

- `modsecurity-rs` deklariert `links = "modsecurity"` und gibt die ausgewählten
  SDK-Pfade mit `cargo::metadata=runtime_paths=...` weiter. Explizites
  `MODSECURITY_LIB_DIR` und pkg-config-`-L`-Auswahl verwenden dieselben Pfade
  für Linken und Metadaten. Die Systemsuche erfindet keinen SDK-Pfad.
- `native-engine` reicht diese Pfade über
  `links = "msconnector_native_engine"` weiter; eigene Testartefakte erhalten
  ebenfalls die Linux-Argumente für Laufzeitpfade.
- Connector-Pakete verwenden
  `modsecurity-connectors/build-support/native-link.rs`. Es liest
  `DEP_MSCONNECTOR_NATIVE_ENGINE_RUNTIME_PATHS` beziehungsweise
  `DEP_MODSECURITY_RUNTIME_PATHS` bei direkter FFI-Nutzung und setzt die
  Link-Argumente jedes finalen Linux-Artefakts. Programme, Tests und `cdylib`-
  Artefakte benötigen dies; Bibliotheksabhängigkeiten garantieren es nicht.
- Finale ELF-`RUNPATH`/`RPATH`- und `NEEDED`-Einträge, Loader-Auflösung und
  tatsächliche Engine-Identität werden getrennt geprüft. `NativeOps` verweigert
  geladene Versionen vor 3.0.18. Ein Laufzeitpfad qualifiziert keine Host-ABI
  und verhindert keine Loader-Umgebungsüberschreibungen.
- `secure_zero(&mut [u8])` verwendet `zeroize::Zeroize` mit der bestehenden
  `compiler_fence(Ordering::SeqCst)`. Response-Capabilities liegen in
  `Zeroizing`-Speicher. Core erzwingt `#![forbid(unsafe_code)]`; Abhängigkeiten
  besitzen ihre getrennt gepflegten Implementierungsgrenzen.

## Alternativen

Verlass auf Link-Argumente aus Abhängigkeiten wurde verworfen: Neue native
Runtime-Tests luden zunächst die ältere Systembibliothek, die der Identitätscheck
abwies. Die fehlenden Pfade der finalen Artefakte behoben den Fehler. Ein
globales `LD_LIBRARY_PATH` ersetzt den Artefaktvertrag nicht. Speicherlöschung
zu entfernen oder eigene volatile Stores wieder einzuführen ist unnötig.

## Konsequenzen

Der ausgewählte SDK-Präfix muss zur Laufzeit verfügbar bleiben. Paketierung
oder Verschieben benötigen einen eigenen Loader-Pfadvertrag und eine Prüfung.
Linux-Ergebnisse belegen keine Unterstützung weiterer Plattformen. Externe
FFI-/Host-Module behalten getrennt geprüfte Unsafe-Grenzen.

## Sicherheitsauswirkung

Versionsverweigerung und Speicherlöschung bleiben aktiv. Laufzeitpfade binden
finale Artefakte bei normaler Loader-Auflösung explizit an das gewählte SDK-
Verzeichnis. Kompilierung und diese ADR zertifizieren nicht sämtliche
Abhängigkeiten, Host-Integrationen oder Laufzeitverhalten.

## Test- und Evidence-Auswirkung

Der lokale Lauf vom 2026-12-22 prüfte die SHA-256 des gepinnten SDK-Archivs und
baute libModSecurity 3.0.18. Alle fünf Dienstprogramme hatten SDK-`RUNPATH` und
`NEEDED libmodsecurity.so.3`. Nach Korrektur des Testartefakt-Pfads bestanden
fünf neue native Runtime-Fälle: Allow und Regelentscheidungen in P1–P4 mit
Finalisierung/Cleanup. Sie stimmten bei verglichenen Entscheidungen, Status,
Regel-IDs und payloadfreien Zählern mit der erhaltenen C-Referenz überein.
Das sind Bibliotheks-/Runtime-Ergebnisse, keine native Host-Abnahme.

## Betroffene Dokumentation

`modsecurity-rs/build.rs`, Connector-Buildskripte und `memory.rs` besitzen die
Implementierung. Der lokale Migrationsplan samt Fortschrittsprotokoll hält
exakte Befehle, Fehler und begrenzte Ergebnisse fest.
