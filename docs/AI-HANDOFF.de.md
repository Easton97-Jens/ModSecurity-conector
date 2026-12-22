# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Aktiver Auftrag und Checkout

Stand **2026-12-22 UTC**. Der Auftrag verlangt den vollständigen funktional
gleichwertigen Ersatz eigenen C-/C++-/Go-Codes durch Rust in allen zehn Profilen
und im Framework. Externe libModSecurity bleibt unverändert und wird nur über
modsecurity-rs verwendet. **Der Gesamtauftrag ist unvollständig.** Referenzen
bleiben bis zur vollständigen Abnahme des jeweiligen Rust-Profils erhalten.

Der ursprüngliche Checkout bleibt auf `rust`; Benutzeränderungen wurden erhalten.
Aktuelle Implementierung ist isoliert unter
`/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`, Branch
`codex/rust-migration-20261222`, ausgewählte Basis
`27fc0e59ffa14042a0fc8eac0930459797af3252` aus `rewrite-rust-connector`.
Der aktuelle Nutzer verlangt die Veröffentlichung des vollständigen Code-/Dokumentations-
Zwischenstands als Draft-PRs mit Ziel `rust`. Die Snapshots sind keine Merge- oder
Produktionsfreigabe. C-Befunde und Rohbelege bleiben lokal und außerhalb der Lieferung.

Lebender Vertrag: `.codex/plans/rust-migration.md`. Lokaler Fortschritt,
erhaltener historischer Plan und Restpfad-Mapping stehen in
`RUST_MIGRATION_PROGRESS.md`, `RUST_MIGRATION_PLAN.local.md` und
`RUST_C_MAPPING.local.md`. Private Logs, SDK, Toolchains und Nachweise liegen unter
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222` (Run-Wurzel).
Historische Host-Ergebnisse der alten Übergabe sind keine frischen Nachweise.

## Aktuelle Implementierung

- Workspace-/Toolchain-MS​​RV ist 1.90. Stable 1.100.1 bleibt unverändert;
  1.90.0 ist tasklokal installiert. Cargo-Cache/Builds liegen außerhalb der Quellen.
- Native und Mock sind gegenseitig ausgeschlossen. Produktions-HAProxy aktiviert
  die Mock-Demonstration nicht mehr. Negative Backend-Auswahlprüfungen bleiben aktiv.
- SDK 3.0.18 wurde aus dem digestgeprüften Upstream-Release extern gebaut;
  System-SDK 3.0.14 bleibt unverändert und wird korrekt von der FFI abgewiesen.
- Cargo-Linkmetadaten erreichen finale Binaries, cdylibs und native Testartefakte;
  Dependency-rpath wird nicht automatisch vererbt. Siehe korrigierten ADR-004.
- Core verbietet eigenes unsafe. Gemeinsame Runtime implementiert geordnete
  Request-/Response-Phasen, Streaming/EOS, Commit, getrennte beobachtete
  Host-Ausgänge, Cancel/Fail, Logging, Finalisierung und Snapshots.
- CompanionRegistry besitzt lebende Transaktionen mit getrennten Pending-/Gesamtgrenzen,
  einmaligen opaken Handles, Preclaim, TTL und Shutdown. Callbacks/Cleanup laufen
  außerhalb des Mutex; Reservierungen bleiben bis nach nativem Cleanup belegt.
- MRC1-Server-Connection verwendet Live-Leases und den bestehenden FrameStream
  mit Deadlines. Listener prüft privaten kanonischen Parent/Ancestors, erzeugt
  einen 0600-Socket, prüft Kernel-Credentials per Selbstprobe, begrenzt Admission
  und entfernt nur seinen ursprünglichen Inode. Keine nativen Engine-Threads.
- NativeOps implementiert RuntimeOps und hält Prozessbesitz bis nach Engine-Cleanup.
  Bestehende Send/Sync-Zusicherungen von LoadedEngine benötigen weiter Prüfung;
  keine sichere projektweite Mehrkern-Worker-Architektur wird bestätigt.
- E4-Autorisierungspipeline ist eingebunden: echte P1/P2-Verarbeitung, Streaming,
  private Trusted-Binding-Provenienz und Antwort-RAII mit Revoke bei Schreibfehler.
  Der begrenzte HTTP-Head-Parser erhält Rohbytes und besteht 290 C-Referenzfälle.
  Core/Contract/Events/FFI/MRC1 erhalten URI-, Host- und Versionsbytes; temporäre
  FFI-C-Strings werden gelöscht. TCP-Verarbeitung und begrenzte Loopback-Listener-
  API verwenden nun echte Endpunkte, absolute Deadlines und RAII-Zulassung.
  Controller/CLI, Private-Binding-Implementierung und Worker bleiben offen. Host-/Dienstadapter
  verwenden die gemeinsame Runtime/MRC1-API noch nicht vollständig. Apache/NGINX
  sind native Gerüste, keine abgenommenen Module. Traefik-Go-Adapter bleiben erhalten.

## Beobachtete Validierung

Alle Ergebnisse beziehen sich auf lokale Änderungen und nummerierte Logs der Run-Wurzel.

| Prüfung | Ergebnis und Grenze |
| --- | --- |
| Aktuelle Workspace-Tests, genehmigter Host-Kontext | **585 passed, 0 failed, 0 ignored** (135, Test-Schritt). Normale Sandbox scheitert an zwei unveränderten chown-Fixtures; nicht abschwächen. |
| Aktueller Workspace-Build aller Targets | Exit 0 (135, Build-Schritt), fünf finale Dienst-Linkage-Prüfungen bestanden. Kein Host-Ladenachweis. |
| Aktuelle Workspace-Dokumentation | Exit 0 mit Warnungen als Fehler (135, Docs-Schritt). |
| Aktuelles fmt | Exit 0 (135, fmt-Schritt). |
| Alle acht Dienst-/Core-/FFI-Crates, Clippy aller Targets | Exit 0 mit Warnungen als Fehler, Stable (133) und MSRV 1.90 (134). Apache-/NGINX-Gerüste bleiben gesonderte offene Fehler. |
| Vollständiges natives make test-rust | Letzter Vollaufruf Exit 2 (135): Apache-/NGINX-Gerüste scheitern an strengem Clippy. Build/Linkage/Tests/Docs bestanden; keine Warnung deaktiviert. |
| Separates aktuelles Mock-Gate | Exit 0 (140), einschließlich erwarteter Ablehnung gemischter/fehlender Backend-Auswahl. |
| Native Runtime und MRC1/HTTP | Neun Tests bestanden (136); einschließlich Rohmetadaten und echter TCP-Autorisierung mit ursprünglicher Response-Transaktion. |
| HTTP-Head-Differential | 290/290 Parser-/Metadatenfälle gleich (139); keine vollständige HTTP-Dienstparität. |
| Cargo-Abhängigkeitsaudit | Exit 0, keine bekannten Schwachstellen/Warnungen (138, cargo-audit 0.23.0, frische Datenbank, deny warnings). |
| Direkter C-/Rust-Runtime-Vergleich | Fünf Fälle gleich (137), identische Regeln/SDK. Exakte C-Referenz und Quellfingerprints erhalten. Nicht alle Profile/Fehlerpfade. |
| Deadline-Mutation | Alle Core-Tests: 9 erkannt, 1 nicht baubar, 1 Timeout, Exit 3 (127). Deterministische Clock-/Poll-Tests: 10 erkannt, 1 nicht baubar, Exit 0 (132). |
| Response-/Registry-Mutation | 297 geprüft: 230 erkannt, 39 übersehen, 28 nicht baubar; Exit 2 (047). Vor E3/neuestem Cleanup; kein Mutations-PASS. |
| Listener / Cleanup-Reservierung | Drei Listener-Fälle (063), 52 Lifecycle-Fälle (065), gleichzeitige Cleanup-Reservierungsprüfung (068) bestanden. |

## Verantwortung und offene Arbeit

Framework-Arbeit startet bei `1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3` auf
Branch `codex/rust-workspace-support-20261222`. Root-/Legacy-Rust-Workspace-
Erkennung ist implementiert; 12 fokussierte Layout-/Adaptertests bestanden (145).
MRTS ist nicht initialisiert und nur lesend. Parent-Inventar: 133 verbleibende
C-/C++-/Go-Pfade; Framework: 146. Detailklassifikation und Parität sind offen.
Kein Parent-Gitlink oder Framework-Revisionspin verändert.

Aktives nächstes Paket: echte stabile Framework-Test-Receipts. Der Runner wählt
nun Root- oder Legacy-Rust-Workspace und erhält exakte Checkout-/Revisionsprüfungen.
Sein bisheriger Parser erwartet weiterhin synthetische Cargo-Testereignisse, die
Stable/MSRV nicht ausgeben (141/142). Nextest 0.9.154 lieferte echte strukturierte
Ereignisse für einen Core-Test unter Stable und Rust 1.90 (146/147); Adapterintegration
und Doctest-Erfassung sind offen. Sein Plan liegt unter
`.codex/plans/rust-workspace-support.md` im Framework. Exaktes Python 3.15.2
und tasklokales Nextest sind außerhalb der Quellen bereitgestellt;
System-Python und Rust bleiben unverändert.

Danach E4-Controller/CLI/Private-Binding und E3-/E4-Dienst-/Differentialnachweise,
anschließend native Host-APIs, Rust-WASM-Ersatz, geprüfte begrenzte Worker,
Framework-/CI-Migration und Host-/Fuzz-/Mutations-/Lastabnahme aller Profile.
ADRs 004–007 beschreiben aktuelle Grenzen. ADR-005 korrigiert frühere Kandidatenbehauptungen anhand primärer Upstream-Referenzen; vollständige Versions-/Lizenz-/MSRV-/Sicherheitsbewertung bleibt offen.

Alle Anforderungen und exakten nächsten Kommandos stehen im lokalen Ausführungsplan
und Run-Ledger `validation.jsonl`. Shell-Kommandos verwenden RTK, explizite tasklokale
SDK-/Cargo-Wurzeln und native Repository-Befehle. Kein Merge ist autorisiert.
C-Befunde gemäß neuester Nutzeranweisung ausschließlich in der lokalen
`C_CODE_FINDINGS.local.md` halten; diese Datei niemals in Commits oder PRs aufnehmen.
