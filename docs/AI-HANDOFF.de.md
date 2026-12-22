# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Aktives Ziel und Autorisierung

Stand 2026-12-22 UTC. Vollständige Migration des eigenen C-/C++-/Go-Codes aller
zehn Profile und des Frameworks nach Rust. **Gesamtarbeit unvollständig.** Externe
libModSecurity bleibt unverändert hinter modsecurity-rs. Referenzen bis zur vollen
Abnahme erhalten. Nutzer autorisiert normale Zwischen-Commits/Pushes und Entwurfs-
PRs mit Ziel rust. Kein Merge, Force-Push oder Master-Integration. C-Befunde nur
in ignorierter lokaler 0600-Datei; lokales Sonar ausgenommen, unabhängige CI aktiv.
Keine Agenten laufen.

## Checkouts und Liefergrenzen

Original-Checkout bleibt auf rust; Benutzeränderungen erhalten. Umsetzung isoliert
unter `/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`,
Branch codex/rust-migration-20261222, Rewrite-Basis
`27fc0e59ffa14042a0fc8eac0930459797af3252`. Parent liefert über
[Entwurfs-PR #580](https://github.com/Easton97-Jens/ModSecurity-conector/pull/580).
Voriger SDK-Zwischenstand 135c629; natives Folgepaket setzt diesen PR fort.
Vor Fortsetzung tatsächliche Git-/PR-Heads und privaten Lieferledger prüfen.

Framework unter modules/ModSecurity-test-Framework ist eigenes Repository,
Branch codex/rust-workspace-support-20261222, Basis
`1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3`,
[Entwurfs-PR #307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307),
voriger Zwischenstand b518a9c. Parent-Gitlink/Index und Revisionspins bleiben auf
ursprünglichem Pin; schmutziges Submodul nicht stagen oder Pins hier ändern.
Nach separater Framework-Promotion den eigenen Update-submodules-Workflow nutzen.
MRTS bleibt uninitialisiert/read-only. Beide Branches vor Integration abgleichen;
ein öffentlicher Zwischenstand erlaubt keinen Merge.

## Aktuelle Implementierung

- Stable 1.100.1 und task-lokales MSRV 1.90.0; schwere Daten/Caches/Toolchains extern.
  SDK ist unverändertes offizielles GitHub-libModSecurity v3.0.19; Archiv-SHA256
  4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81. Laufzeit3.0.19,
  39 Symbole und finale Service-Linkauswahl bestätigt. API-Minimum3.0.18;
  System 3.0.14 bleibt unverändert/abgewiesen.
- Core verbietet Unsafe-Code: validierte besessene Konfiguration, geordnete
  Request-/Response-Phasen, EOS/Commit, Engine-/beobachtete Host-Ausgänge,
  Cancel/Fail/Timeout, P5/Finalisierung/Snapshots und lebende begrenzte Companions.
  Leases halten Reservierungen durch Cleanup außerhalb der Registry-Sperre.
- MRC1-Listener/-Verbindungen und Autorisierungs-/Parser-/TCP-/Loopback-APIs
  sind implementierte Komponenten. Controller/CLI, echtes Private-Binding-
  Backend, begrenzte Worker, volle Dienstübernahme/Fehler-/Differentialabnahme
  offen. Fünf Service-ELFs bauen mit korrektem SDK; keine All-Host-Abnahme.
  Traefik-Go-Middleware bleibt.
- NativeOps verbietet eigenen Unsafe-Code. LoadedEngine ohne ungeprüftes
  Send/Sync; Compile-fail-Doctests schützen Thread-Bindung. Rc/Weak teilen nur
  auf Besitzerthread; Regelsätze bleiben getrennt. Engine-Drop vor letzter
  Prozessreservierungsfreigabe. FFI-RwLock bleibt erhalten.
- NGINX besitzt echte ABI-/Exporttabellen, Direktiven/Merge/Validierung, private
  Master-Vorbereitung, Worker/Reload, Pool-eigene self_cell-Requests, asynchrone
  Bodies, Header-/Body-/Log-Filter und gemeinsame P1-P5/Cleanup. Speicherbytes
  geliehen; vorhandene Dateideskriptoren dupliziert und in begrenzten gelöschten
  Chunks ohne Verbrauch der Host-Offsets gelesen.
- NGINX-Standard-Phase4Off erhält Engine-Body-Inspektion. Safe verlangt exakte
  abgeschlossene/committed Regelberechtigung und erfasst echte Fortsetzung ohne
  Wiederöffnung terminaler Phasen. Strict verkürzt Client-Antwort; vollständige
  Transportmetadaten offen. Synchrones Budget nach Rückkehr ohne harte
  Unterbrechung; genaue bisherige Timing-Parität offen.
- Offizielles ngx0.5.1 plus nginx-sys-Git
  1070e741708843c0b1c8fa740df7abf4e0c89e3f nutzt bindgen0.73.2 für kanonisches
  1.31.8-Layout. Targets je ABI getrennt. Vendored-CI-Host 1.30.4. self_cell1.3.0
  bindet Besitzer/Geliehenes; keine selbst berechneten Bitfeld-Offsets.
- Apache bleibt ausdrücklich Gerüst. Echtes Modul/Hooks/Filter/APR und
  Prefork-/Worker-/Event-Lifecycle sind nächstes größeres natives Paket.
  HAProxy HTX/lighttpd nativ und Rust-WASM-Ersatz bleiben offen.
- Framework-Root-/Legacy-Erkennung, nextest0.9.154-Schema2-Receipts, exakte
  Quell-/Inventar-/Testergebnisse, getrennte Streams, Rustdoc-Zusätze und
  Supervision implementiert. Native NGINX-CLI getrennt vom Standardinventar mit
  echter Host-Preflight. Common-FNV-Projektion mit lighttpd geteilt; Hash-
  Konsistenz ist keine Authentifizierung.

## Aktuell beobachtete Prüfungen

| Prüfung | Ergebnis und Grenze |
| --- | --- |
| Stable-vollständiges make test-rust, striktes Clippy | Exit 0 (225):592 Engine-Tests, zwei Compile-fail-Doctests, fünf Service-Loader-Prüfungen, Fmt/Docs/All-Target-Build/Clippy, 18 Mock-Tests, zwei negative Backend-Auswahlen. |
| MSRV 1.90-Framework-make-rust-test | Exit 0 (223):592 eindeutige Tests, zwei Doctests, alle neun Pakete inventarisiert/ausgeführt. |
| MSRV 1.90-vollständiges striktes All-Target-Clippy | Exit 0 (228). |
| Aktuelle native Runtime-Tests | Elf bestanden (229), darunter Shared-/Weak-Besitz und vertrauenswürdige P1-P5/Safe-Beobachtung. |
| Aktueller direkter C-/Rust-Runtime-Vergleich | Fünf gleiche Fälle, SDK 3.0.19 und exakte erhaltene C-Revision (230). Keine All-Profil-/Fehlerqualifikation. |
| Natives NGINX 1.28.3/1.30.4/1.31.8 | Je27 H1-Fälle (226/224/227), 123 Ereignishashes/-Vorgänger, 26 Cleanups, echte Worker/Reload, sauberer Teardown. Nur begrenztes H1. |
| Framework-Regressionen | 42 gezielte Fälle (222), sechs bestehende Common-/lighttpd-Ereignisfälle (221), eigenständige CI-Receipt-/Native-Guards (231), alle Exit 0. |
| Aktuelles cargo-audit | Exit 0, frische Datenbank, abgewiesene Warnungen (215);60 neue Pakete/MSRV-/Lizenzmetadaten geprüft. |
| Älterer HTTP-Differentialtest | 290 gleiche Parser-/Metadatenfälle (139), vor aktuellem Host-Paket. |
| Ältere Mutation | Breite Response-/Registry:39 Misses/28 unviable (047). Gezielte Deadline:10 caught/1 unviable (132). Kein vollständiger Mutations-PASS. |

Fehlgeschlagene Zwischenreceipts/-logs bleiben erhalten: altes Binding-ABI,
Safe-Beobachtungsversuch, Rust-Test-Kompilierfehler und Rustdoc-Receipt220. Fixes
besitzen separate spätere Nachweise. Historische Fehler nicht in Erfolge
umschreiben. Aktuelle Dokumentation/Generatoren/CI werden bei Lieferung abgeglichen;
vorherige öffentliche Heads qualifizieren den neuen Commit nicht.

## Reproduktion und nächste Arbeit

Lebende Pläne: .codex/plans/rust-migration.md und im Framework
.codex/plans/rust-workspace-support.md. Gewünschte lokale Fortschritts-/Plan-/
C-Mapping-/Befunddateien weiterführen. Ursprüngliches Inventar enthält 133 Parent-
und 146 Framework-C-/C++-/Go-Pfade; Klassifikation/volle Parität offen. Zweisprachige
Roadmap und NGINX-Crate-Leitfaden enthalten aktuelle Grenzen.

Privater Run-Root:
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222`.
Dort validation.jsonl, run-check.py, delivery.json, SDK, Werkzeuge und Logs. Framework-
Run liegt unter entsprechendem externem ModSecurity-test-Framework-Verzeichnis.
Explizite Checkout-/Revisionsauswahl, Framework-Python und externe Ausgabe/Temps
verwenden; globale exportierte Pfade können auf älteres Checkout zeigen.
Alle Shell-Befehle über RTK. Quellbindungen vor/nach Kindern geprüft: Source-
Änderungen vor gebundenen Host-/Framework-Läufen abschließen.

Native Zwischenlieferung/CI-Abgleich abschließen, dann echte Apache-ABI/Pools/
Hooks/Filter/MPM implementieren. Vollständigen Originalauftrag fortsetzen: alle
nativen/externen Profile, E3/E4-Verwaltung/Dienstübernahme, begrenzte Mehrkernarchitektur,
restliches Framework-C/Go, komplette Host-/Protokoll-/Differential-/Fehler-/Fuzz-/
Mutations-/Last-/Ressourcenqualifikation, Abhängigkeitskatalog und CI/Dokumentation.
Nicht nach einem Modulbuild oder diesem begrenzten NGINX-Zwischenstand stoppen;
Gesamtziel nicht abschließen, solange Anforderungen offen sind.
