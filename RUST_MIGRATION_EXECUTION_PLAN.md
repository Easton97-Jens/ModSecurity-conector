# Rust-Migration - Detaillierter Ausführungsplan

**Erstellt:** 2026-12-21
**Aktualisiert:** 2026-12-21
**Ziel:** Vollständige Ersetzung aller projekteigenen C/C++/Go-Implementierungen durch Rust (außer libModSecurity als externe Engine über modsecurity-rs)

## Reifegrad-Modell

Jeder Connector wird nach folgenden Stufen bewertet:
1. **COMPILED** - Der Crate baut erfolgreich (cargo build --package <crate> --lib)
2. **HOST_LOADED** - Der Crate kann vom Host geladen werden (load_module/LoadModule/etc. funktioniert)
3. **FUNCTIONALLY_INTEGRATED** - Der Rust-Code ist in den Host-Regelpfad eingebunden (Requests werden durch den Rust-Engine verarbeitet)
4. **FULLY_TESTED** - Host-Akzeptanztests bestehen: Allow/Deny, Audit, P1-P4, Body-Limits, Timeout, Cancellation
5. **PRODUCTION_READY** - Vollständig produktionsreif, Altcode entfernt

## Aktueller Stand (Stand 2026-12-21)

| Connector | Profil | COMPILED | HOST_LOADED | FUNCTIONALLY_INTEGRATED | FULLY_TESTED | PRODUCTION_READY |
|-----------|--------|----------|-------------|------------------------|--------------|------------------|
| NGINX | native-httpd-module | ✅ | ❌ | ❌ | ❌ | ❌ |
| Apache | native-httpd-module | ✅ | ❌ | ❌ | ❌ | ❌ |
| HAProxy | HTX | ✅ | ❌ | Teilweise (HTX Mapper) | ❌ | ❌ |
| HAProxy | SPOP/SPOE | ✅ | ❌ | Teilweise (SPOP Codec) | ❌ | ❌ |
| lighttpd | patched | ✅ | ❌ | ❌ | ❌ | ❌ |
| lighttpd | stock | ✅ | ❌ | ❌ | ❌ | ❌ |
| Traefik | native UDS | ❌ | ❌ | ❌ | ❌ | ❌ |
| Traefik | forwardAuth | ❌ | ❌ | ❌ | ❌ | ❌ |
| Envoy | ext_proc | ✅ | ❌ | Teilweise | ❌ | ❌ |
| Envoy | ext_authz | ❌ (PoC nur) | ❌ | ❌ | ❌ | ❌ |

## Meilensteine und Aufgaben

### M1: Bibliotheksevaluierung (abgeschlossen - ADR-006)
- ✅ thiserror (v2) als Workspace-Dependency aufgenommen
- ✅ num_enum (v0.7) als Workspace-Dependency aufgenommen
- ✅ Security-Crates (secrecy, subtle, getrandom, tempfile, ipnet) als optionale Ergänzung dokumentiert
- ✅ QA-Crates (cargo-audit, cargo-deny, cargo-geiger, cargo-nextest, cargo-llvm-cov) für CI dokumentiert
- ⏳ envoy_extproc_sdk und ext-proc-http-bridge erneut bewerten (MSRV > 1.90 nicht als Ablehnungsgrund)
- ⏳ apache-rs, apr, apr-sys erneut als Abhängigkeiten für natives Apache-Modul prüfen

### M2: Connector-Crates funktional vervollständigen (Hauptarbeit)

#### M2a: NGINX nativ (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] request_head Mapping vervollständigen (URI, Host, Methode, Header, Body-Länge)
- [ ] response_head Mapping vervollständigen (Status, Header, Body-Länge)
- [ ] P1 (Request Headers) - Engine-Aufruf in access_handler
- [ ] P2 (Request Body) - Body-Chunks an Engine übergeben
- [ ] P3 (Response Headers) - Engine-Aufruf in header_filter
- [ ] P4 (Response Body) - Body-Chunks an Engine übergeben
- [ ] P5 (Logging) - Audit-Event schreiben
- [ ] Intervention-Behandlung (Allow/Deny/Redirect)
- [ ] Host-Akzeptanztest mit echtem NGINX

#### M2b: Apache nativ (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] request_head Mapping (unparsed_uri, Host, Header)
- [ ] response_head Mapping
- [ ] P1-P5 Implementierung in Apache Hooks
- [ ] Intervention-Behandlung
- [ ] Host-Akzeptanztest mit echtem Apache

#### M2c: HAProxy HTX (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] HTX Filter-Registrierung vervollständigen
- [ ] HTX Header-Mapping in Request/Response
- [ ] Engine-Integration in HTX Filter-Callbacks
- [ ] Intervention-Behandlung
- [ ] Host-Akzeptanztest mit echtem HAProxy

#### M2d: HAProxy SPOP (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] SPOP Session-Dispatcher
- [ ] SPOP Frame-Codec (bereits implementiert in spop.rs)
- [ ] Engine-Integration in SPOP Agent
- [ ] Intervention-Behandlung
- [ ] Host-Akzeptanztest mit echtem HAProxy

#### M2e: lighttpd patched (COMPILED → HOST_LOADED)
- [ ] lighttpd Plugin-Handler implementieren
- [ ] Request/Response Mapping
- [ ] Engine-Integration
- [ ] Host-Akzeptanztest

#### M2f: lighttpd stock (COMPILED → HOST_LOADED)
- [ ] Sidecar Binary vervollständigen
- [ ] HTTP/1.1 Proxy zu lighttpd Origin
- [ ] Engine-Integration im Sidecar
- [ ] Host-Akzeptanztest

#### M2g: Traefik native UDS (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] MSE1 Frame-Codec (bereits in engine_wire.rs)
- [ ] UDS Session-Management
- [ ] Engine-Integration
- [ ] Host-Akzeptanztest

#### M2h: Traefik forwardAuth (❌ → FUNCTIONALLY_INTEGRATED)
- [ ] HTTP forwardAuth Endpunkt implementieren
- [ ] Engine-Integration
- [ ] Host-Akzeptanztest

#### M2i: Envoy ext_proc (COMPILED → FUNCTIONALLY_INTEGRATED)
- [ ] gRPC Stream-Verarbeitung vervollständigen
- [ ] Engine-Integration in alle Phasen
- [ ] Intervention-Behandlung
- [ ] Host-Akzeptanztest

#### M2j: Envoy ext_authz (❌ → FUNCTIONALLY_INTEGRATED)
- [ ] gRPC ext_authz Service implementieren
- [ ] Engine-Integration
- [ ] Allow/Deny Entscheidung
- [ ] Host-Akzeptanztest

### M3: Common Runtime vervollständigen (E2d2, E2e)
- [ ] Response Companion Registry (E2d2) - registry.rs existiert, muss vervollständigt werden
- [ ] HTTP Authorization Service (E4) - common/runtime/http_authorization_service.c portieren
- [ ] Response Companion Transport (E3) - common/runtime/response_companion_transport.c portieren

### M4: Host-Akzeptanztests (alle Profile)
- [ ] Allow-Test (Request wird durchgelassen)
- [ ] Deny-Test (Request wird mit 403 blockiert)
- [ ] Audit-Treffer verifizieren (Regel-ID im Audit-Log)
- [ ] P1-P4 Phasen-Verifizierung (je nach Profil)
- [ ] Body-Limit-Test
- [ ] Timeout-Test
- [ ] Cancellation-Test
- [ ] HTTP/1.1, HTTP/2, HTTP/3 (je nach Profil unterstützt)

### M5: Altcode entfernen (nach erfolgreichem Ersatz)
- [ ] common/runtime/*.c/*.h entfernen (nach E2d2, E2e, E3 Verifikation)
- [ ] connectors/*/*.c/*.h entfernen (nach jeweiligem Profil-Abnahme)
- [ ] connectors/*/*.go entfernen (nach jeweiligem Profil-Abnahme)
- [ ] connectors/profile_registry.c/.h entfernen
- [ ] Veraltete Build-Ziele und CI-Konfiguration bereinigen

### M6: Bibliotheksevaluierung (MSRV 1.90)
- [ ] envoy_extproc_sdk erneut bewerten (nicht wegen MSRV ablehnen)
- [ ] ext-proc-http-bridge erneut bewerten
- [ ] apache-rs, apr, apr-sys erneut als Abhängigkeiten für natives Apache-Modul prüfen
- [ ] ADR-006 aktualisieren

### M7: Parallelverarbeitung (ADR-007)
- [ ] tokio für asynchrone Netzwerkverarbeitung in externen Diensten
- [ ] std::thread für begrenzte Engine-Worker-Pools
- [ ] Worker-Anzahl konfigurierbar (Umgebungsvariable, Default: CPU-Kerne, Max 64)
- [ ] Keine unbeschränkten Thread-Pools oder Warteschlangen

### M8: Vollständige Tests
- [ ] Unit-Tests (alle Crates)
- [ ] Integrationstests (alle Connector-Crates)
- [ ] Host-Akzeptanztests (alle Profile)
- [ ] Differentialtests (C vs Rust)
- [ ] Mutationstests
- [ ] Lasttests / Benchmarks (1, 2, 4, 8, 16 Worker)
- [ ] Parallelitätstests

### M9: Abschlussprüfung
- [ ] 0 verbleibende projekteigene .c/.h/.cc/.cpp/.go-Dateien (außer libModSecurity)
- [ ] cargo build --workspace --all-targets --release erfolgreich
- [ ] cargo test --workspace erfolgreich
- [ ] cargo clippy --all-targets erfolgreich
- [ ] cargo fmt --check erfolgreich
- [ ] Doku EN/DE aktuell
- [ ] Change Record erstellt

## Risiken und Abhängigkeiten

- Framework-Pin libModSecurity v3.0.17 → v3.0.18 (Framework-Repo, eigener PR)
- Native Host-Bindings erfordern Host-Build-Tools (apxs, NGINX-Modul-Build, HAProxy-Staticlib, lighttpd-Modul-Build)
- `unsafe` an FFI-Grenzen pro Connector ist dokumentierte Ausnahme (ADR-004)
- Jedes Profil muss eigenständig gebaut werden können

## Validierungsbefehle

```sh
P=/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
cargo build --offline --locked --workspace --all-targets --release
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
cargo test --offline --locked --workspace
cargo clippy --all-targets
cargo fmt --check
```
