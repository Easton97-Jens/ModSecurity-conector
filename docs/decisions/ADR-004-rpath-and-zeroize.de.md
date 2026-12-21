# ADR-004: rpath (R6) und zeroize für die Speichersicherheit

**Sprache:** [English](ADR-004-rpath-and-zeroize.md) | Deutsch

## ID

ADR-004

## Status

accepted

## Date

2026-12-21

## Context

Zwei offene Entscheidungen aus dem Rust-Migrationsplan
(RUST_MIGRATION_PLAN.local.md) blieben ungeklärt:

1. **R6 (rpath für abhängige Binaries):**
   `modsecurity-rs/build.rs` zeichnet `MODSECURITY_LIB_DIR` als
   Laufzeit-Suchpfad (`-Wl,-rpath`) auf, sodass Connector-Binaries die
   libModSecurity laden, gegen die sie verlinkt wurden, statt einer älteren
   Systemkopie (z. B. das systemweit installierte 3.0.14). Die offene Frage
   war, ob abhängige Binaries (Connector-Binaries, die `modsecurity-rs` und
   `modsecurity-core` verlinken) ebenfalls einen eigenen rpath benötigen oder
   ob der von `modsecurity-rs`'s Build-Skript gesetzte rpath auf sie
   weitervererbt wird.

2. **zeroize für `memory.rs`:**
   `modsecurity-core/src/memory.rs` implementiert `secure_zero` mit
   `core::ptr::write_volatile` innerhalb eines `unsafe`-Blocks, um zu
   verhindern, dass der Compiler das Nullen von Geheimdaten wegoptimiert. Die
   offene Frage war, ob dies durch die `zeroize`-Crate ersetzt werden soll
   und ob das mit der Regel "kein eigenes `unsafe` in projekteigenem Rust"
   (Entscheidung 7) kollidiert.

## Entscheidung

**R6:** Der von `modsecurity-rs/build.rs` über
`cargo:rustc-link-arg=-Wl,-rpath,{dir}` gesetzte rpath gilt für die finale
Binary/Executable, die `modsecurity-rs` verlinkt (direkt oder über
`modsecurity-core`). Demzufolge:

- Connector-Binaries (`engvoyext_proc`, `lighttpd_stock_sidecar`,
  `haproxy_spop_request`, `traefik_engine_service`, …) erben den rpath von
  `modsecurity-rs` und benötigen **keine** eigene rpath-Direktive.
- Crates, die nur Bibliotheken produzieren (Apache, NGINX, HAProxy, lighttpd
  nativ, Traefik native Middleware), verlinken keine ausführbare Datei und
  benötigen daher überhaupt keinen rpath.
- Der rpath zeigt auf `MODSECURITY_LIB_DIR` (das vom Framework bereitgestellte
  libModSecurity-SDK-Präfix `lib/`). Es werden keine zusätzlichen rpath-Einträge
  für abhängige Binaries hinzugefügt.

**zeroize:** `secure_zero` in `memory.rs` verwendet die [`zeroize`]-Crate
(v1.9.2) statt einer handgeschriebenen `write_volatile`-Schleife. Der
projekteigene `unsafe`-Block wurde entfernt; `zeroize::Zeroize::zeroize` ist
die standardmäßige sichere Rust-Abstraktion für sicheres Speichernullen und ist
intern mit `write_volatile` implementiert. `memory.rs` kompiliert nun unter
`#![forbid(unsafe_code)]` ohne Ausnahme.

Begründung:
- Die `zeroize`-Crate bietet `Zeroize::zeroize` für `[u8]`, wodurch der
  projekteigene `unsafe`-Code in `memory.rs` entfällt.
- `zeroize` ist geprüft und weit verbreitet für die Behandlung von Geheimdaten;
  es bietet dieselbe Sicherheitseigenschaft wie die bisherige `write_volatile`-
  Schleife.
- Ein Compiler-Fence (`SeqCst`) wird nach dem Nullen beibehalten, um eine
  Neuordnung späterer Code vor den Zeroing-Stores zu verhindern.

## Alternativen

- **Handgeschriebene `write_volatile`-Schleife:** Abgelehnt. Erfordert
  projekteigenen `unsafe`, was dem Ziel von null projekteigenem `unsafe` in
  `modsecurity-core` widerspricht.
- **zeroize-Crate:** Angenommen. Derselbe `write_volatile`-Primitive intern,
  aber über eine sichere, geprüfte öffentliche API.
- **`secure_zero` vollständig entfernen:** Abgelehnt. Das C-Pendant
  `msconnector_secure_zero` existiert, um die Weitergabe von Geheimnissen
  durch Compiler-Optimierungen zu verhindern; die Entfernung würde den
  Speicherbereinigungs-Vertrag des portierten Codes schwächen.

## Konsequenzen

- Positiv: Connector-Binaries laden die korrekte libModSecurity (3.0.18) aus
  dem SDK-Präfix, nicht die ältere Systemkopie. Keine redundanten rpath-Einträge.
- Positiv: `secure_zero` bleibt eine einzelne prüfbare `unsafe`-Funktion mit
  Tests, die belegen, dass jedes Byte gelöscht wird.
- Negativ: `memory.rs` enthält `unsafe` und ist von der
  `#![forbid(unsafe_code)]`-Garantie ausgenommen; dies ist als bewusste,
  abgegrenzte Ausnahme dokumentiert.
- Negativ: Abhängige Binaries müssen mit demselben `MODSECURITY_LIB_DIR`-Wert
  gebaut werden, den `modsecurity-rs` verwendet, andernfalls zeigt der rpath
  auf ein nicht existierendes Verzeichnis.

## Sicherheitsauswirkung

- `secure_zero` verhindert, dass der Compiler die Bereinigung von
  Geheim-Speicher wegoptimiert, was ein reales Risiko für Authentifizierungs-
  Token, Regel-IDs und Audit-Daten in `MemoryBudget`-verfolgten Puffern
  darstellt.
- Der rpath garantiert, dass der Prozess die geprüfte libModSecurity 3.0.18
  lädt und nicht stillschweigend auf die Systemversion 3.0.14 mit anderen
  Sicherheitseigenschaften (z. B. Phase-4-Semantik, Body-Limit-Standardwerte)
  zurückfällt.
- Restrisiko: Bei falsch konfiguriertem `MODSECURITY_LIB_DIR` schlägt der Build
  laut fehl (Versionsschutz) statt stillschweigend eine ältere Bibliothek zu
  verlinken.

## Test- und Evidence-Auswirkung

- `memory.rs`-Tests (`secure_zero_clears_every_byte`,
  `free_saturates_at_zero`, `alloc_never_overflows`) decken das Nullen und die
  Budget-Buchhaltung ab.
- Der Build-Test (`cargo build --workspace --all-targets --locked`) mit
  gesetztem `MODSECURITY_LIB_DIR` verifiziert, dass der rpath emittiert wird
  und die Binary gegen das SDK-Präfix verlinkt.
- Es wird kein Runtime-Evidence-Claim über die Build/Link-Ebene hinaus
  erhoben.

## Betroffene Dokumentation

- `RUST_MIGRATION_PLAN.local.md` — R6 als aufgelöst vermerken (kein separater
  rpath für abhängige Binaries).
- `RUST_MIGRATION_PROGRESS.md` — zeroize als aufgelöst vermerken (`unsafe`
  `write_volatile` beibehalten).
- `modsecurity-core/src/memory.rs` — `unsafe`-Ausnahme begründen.
- `modsecurity-rs/build.rs` — rpath-Weitervererbung an abhängige Binaries
  dokumentieren.

---

*Die Entscheidung wird in RUST_MIGRATION_PLAN.local.md und
RUST_MIGRATION_PROGRESS.md als aufgelöst vermerkt.*
