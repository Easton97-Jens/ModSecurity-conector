# ADR-007: Projektweite Architektur für sichere Parallelverarbeitung

**Sprache:** [English](ADR-007-parallel-processing.md) | Deutsch

## ID

ADR-007

## Status

accepted

## Date

2026-12-21

## Context

Die Rust-Migration benötigt eine Architektur für sichere Parallelverarbeitung
über mehrere CPU-Kerne, die die folgenden Anforderungen erfüllt:

1. Mehrere unabhängige ModSecurity-Transaktionen sollen sicher parallel
   verarbeitet werden.
2. Die Reihenfolge der ModSecurity-Phasen P1 bis P5 innerhalb einer einzelnen
   Transaktion bleibt erhalten.
3. Die vorhandenen Worker- und Thread-Modelle der nativen Apache-, NGINX-,
   HAProxy-, Envoy- und lighttpd-Module werden verwendet.
4. Für externe Rust-Dienste werden begrenzte Engine-Worker-Pools und
   asynchrone Netzwerkverarbeitung implementiert.
5. Der prozessweite RwLock in modsecurity-rs wird auf unnötige Serialisierung
   und Lock-Contention geprüft; notwendige Sicherheitsmechanismen bleiben
   erhalten.
6. Keine unbeschränkten Thread-Pools oder Warteschlangen; Worker-Anzahl und
   Ressourcenlimits sind konfigurierbar.
7. Keine ungeprüfte Implementierung von unsafe Send oder unsafe Sync für
   native Engine- und Host-Handles.

Der aktuelle Stand (RUST_MIGRATION_PLAN.local.md, Dokumentation vom
2026-12-18) sieht bereits vor:

- Ein `SharedEngine` (Engine + eingefrorener RuleSet) als `Send + Sync`
- `Transaction` als `Send`, nicht `Sync` (eine Transaktion pro Stream, nie
  gleichzeitig benutzt)
- Ein prozessweiter RwLock in modsecurity-rs, der alle Engine-Aufrufe
  serialisiert
- libModSecurity v3.0.18 unterstützt das Muster „eine Engine + ein RuleSet,
  geteilt von mehreren Threads, jeder Thread erzeugt eigene Transaktionen“

## Entscheidung

### Threading-Modell

Das Projekt verwendet **keine** der evaluierten Crates (rayon, crossbeam,
crossbeam-channel, parking_lot, dashmap, arc-swap) als neue
Runtime-Abhängigkeit. Stattdessen:

- **tokio** (bereits vorhanden) für asynchrone Netzwerkverarbeitung in
  externen Diensten (Envoy ext_proc/ext_authz, Traefik forwardAuth,
  lighttpd stock sidecar).
- **std::thread** (keine externe Crate) für begrenzte Engine-Worker-Pools,
  wobei die Worker-Anzahl über Umgebungsvariablen konfigurierbar ist.
- **std::sync::Mutex** / **std::sync::RwLock** (kein parking_lot, kein
  dashmap) für Synchronisation, da die Contention durch den prozessweiten
  RwLock in modsecurity-rs ohnehin dominiert wird.

### Send/Sync-Garantien

- `Engine`, `RuleSet` und `Transaction` in modsecurity-rs bleiben `!Send` /
  `!Sync` (kein `unsafe Send` / `unsafe Sync`).
- Ein `SharedEngine`-Wrapper (Engine + eingefrorener RuleSet) wird als
  `Send + Sync` implementiert, mit dokumentierter Begründung:
  - libModSecurity v3.0.18 unterstützt das Teilen einer Engine über mehrere
    Threads (Upstream-Beispiel `examples/multithread`).
  - `@pm`-Operatorzustand ist pro-Auswertung, Suchbaum wird nur gelesen.
  - Prozessweite Zustände (Rule-Parser, Shared-Files-Map, msc_cleanup)
    werden durch den prozessweiten RwLock in modsecurity-rs serialisiert.
- `Transaction` ist `Send`, nicht `Sync`: eine Transaktion pro Stream,
  nie gleichzeitig benutzt.

### Transaktionsverarbeitung

- Jede Connector-Instanz (Apache Worker, NGINX Worker, HAProxy Prozess,
  Envoy Worker, lighttpd Prozess) hat genau **eine** Engine pro Prozess.
- Transaktionen werden pro Request/Connection erstellt und nach Finish/Cleanup
  freigegeben.
- Die Phasen P1–P5 werden strikt sequenziell innerhalb einer Transaktion
  verarbeitet (zustandsbasierte Zustandsmaschine in
  `modsecurity-core::runtime::connector_runtime`).
- Parallele Verarbeitung erfolgt auf Transaktions-Ebene, nicht auf
  Phasen-Ebene: mehrere Transaktionen können parallel in verschiedenen
  Phasen sein, solange jede einzelne Transaktion die Phasenordnung einhält.

### Worker-Pools und Ressourcenlimits

- Für externe Rust-Dienste (Envoy, Traefik, lighttpd stock) wird ein
  begrenzter Worker-Pool mit konfigurierbarer Größe (Umgebungsvariable,
  Default: Anzahl CPU-Kerne, Maximum 64) verwendet.
- Keine unbeschränkten Warteschlangen; Backpressure wird über
  tokio-Semaphore (bereits in `engvoyext_proc/src/server.rs` implementiert)
  realisiert.
- Timeout und Cancellation über tokio::signal / tokio::time.

### Begutachtete Crates

| Crate | Entscheidung | Begründung |
|---|---|---|
| tokio | bereits vorhanden | Asynchrone Netzwerkverarbeitung für externe Dienste |
| rayon | nicht benötigt | CPU-bound Parallelisierung nicht erforderlich (Engine ist I/O- und Regel-Limitiert) |
| crossbeam | nicht benötigt | std::sync::Mutex/RwLock ausreichend |
| crossbeam-channel | nicht benötigt | tokio-mpsc für async Kanäle |
| parking_lot | nicht benötigt | std::sync::Mutex ausreichend, Contention durch RwLock dominiert |
| dashmap | nicht benötigt | Keine hochkonkurrenten Maps benötigt |
| arc-swap | nicht benötigt | Konfiguration wird einmal geladen |
| loom | für CI | Concurrency-Testing in CI (keine Runtime-Abhängigkeit) |

## Alternativen

- **rayon für CPU-bound Parallelisierung**: Abgelehnt. Die Engine ist nicht
  CPU-bound (Regel-Evaluierung, Body-Inspektion), sondern I/O- und
  Regel-Limitiert. rayon würde unnötige Komplexität einführen.
- **parking_lot/dashmap**: Abgelehnt. std::sync::Mutex/RwLock sind
  ausreichend; die Contention wird durch den prozessweiten RwLock in
  modsecurity-rs dominiert, nicht durch interne Maps.
- **arc-swap für Konfiguration**: Abgelehnt. Konfiguration wird einmal beim
  Start geladen und nie zur Laufzeit geändert.

## Konsequenzen

- Positiv: Keine neuen Runtime-Abhängigkeiten für Parallelisierung.
- Positiv: Bestehendes threading-Modell (tokio + std::thread) bleibt erhalten.
- Positiv: Phasenordnung P1–P5 pro Transaktion ist durch Zustandsmaschine
  garantiert.
- Positiv: Keine unsicheren unsafe Send/Sync-Implementierungen.
- Negativ: Die Engine-Parallelisierung ist durch den prozessweiten RwLock
  in modsecurity-rs serialisiert; dies ist jedoch notwendig für
  libModSecuritys prozessweiten Zustand.

## Sicherheitsauswirkung

- Der prozessweite RwLock verhindert Race Conditions bei paralleler
  Engine-Nutzung.
- Eine Engine pro Prozess verhindert Zustandsleckage zwischen Connectoren.
- Keine unsicheren Thread-Handles durch `unsafe Send`/`Sync`.

## Test- und Evidence-Auswirkung

- Concurrency-Tests mit `loom` in CI (keine Runtime-Abhängigkeit).
- Benchmarks mit 1, 2, 4, 8, 16 Workern (soweit Hardware erlaubt).
- Messung: Requests pro Sekunde, CPU-Auslastung, RAM-Verbrauch, Latenz
  p50/p95/p99, Lock-Wartezeiten, Überlastverhalten.
- Differentialtests gegen C-Referenz bleiben unverändert.

## Betroffene Dokumentation

- `RUST_MIGRATION_PLAN.local.md` — Parallelisierungs-Architektur dokumentiert.
- `RUST_MIGRATION_PROGRESS.md` — Status aktualisiert.
- `modsecurity-rs/src/lib.rs` — Send/Sync-Garantien dokumentiert.
- `modsecurity-core/src/runtime/connector_runtime.rs` — Phasenordnung
  dokumentiert.

---

*Die Parallelisierungs-Architektur ist dokumentiert und leitet die
Implementierung aller Connector-Profile.*
