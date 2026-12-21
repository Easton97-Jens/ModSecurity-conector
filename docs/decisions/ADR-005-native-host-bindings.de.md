# ADR-005: Native Host-Bindings für Connector-Profile

**Sprache:** [English](ADR-005-native-host-bindings.md) | Deutsch

## ID

ADR-005

## Status

accepted

## Date

2026-12-21

## Context

Die Rust-Migration ersetzt allen projekteigenen C/C++/Go-Code (außer der
externen libModSecurity-Engine) durch Rust. Für jedes der zehn logischen Host-
Profile muss die Migration entscheiden, wie der Rust-Connector ausgeführt wird:

1. **Nativer In-Host-Modul** (vom Host über C-ABI geladen, z. B. Apache-Modul,
   NGINX-Modul, HAProxy-HTX-Filter, lighttpd-gepatchtes Modul), oder
2. **Externer Dienst/Sidecar** (getrennte Rust-Binary, die über UDS/TCP/gRPC
   mit dem Host kommuniziert, z. B. lighttpd-Stock-Sidecar, Traefik-Engine-
   Dienst, HAProxy-SPOP-Agent), oder
3. **Hybrid** (nativer Host-Einstieg, der an einen externen Rust-Dienst
   delegiert), oder
4. **WASM-Plugin** (Rust als WASM kompiliert, vom Host über eine WASM-Runtime
   gehostet, z. B. Traefik-native Middleware via http-wasm).

Die C-Referenzimplementierungen leben in `connectors/<host>/src/` und stellen
die Host-API-Oberfläche, Hooks/Filter/Middleware, Host-Konfiguration,
Objekt-Lebenszeiten und Host-Aktionen bereit, die der Rust-Ersatz abbilden
muss.

## Entscheidung

Jedes logische Profil wird unabhängig nach seiner tatsächlichen Host-Topologie
migriert. Native In-Host-Module werden bevorzugt, wo sie alle erforderlichen
Funktionen zuverlässig und sicher abbilden können:

| Profil | Ansatz | Rust-Artifact | Host-Integration |
|---|---|---|---|
| Apache | nativer In-Host-Modul (cdylib) | `cdylib` + C-ABI-Exporte | Apache `module`-Struktur, Request-/Response-Hooks, Cleanup, geladen via `LoadModule` |
| NGINX | nativer In-Host-Modul (cdylib) | `cdylib` + C-ABI-Exporte | NGINX `ngx_module_t`, Access-/Header-/Body-Filter, Logging, geladen via `load_module` |
| HAProxy HTX | nativer In-Host-Filter | Staticlib im HAProxy-Build | HTX-Filter-Registrierung, Header-Map, Frontend-Status. **Keine Crate verfügbar** — erfordert projekteigene C-ABI-FFI-Bindings gegen HAProxy-interne HTX-API (analog zu `modsecurity-rs` für libModSecurity). |
| HAProxy SPOP/SPOE | externer Agent-Dienst | Rust-Binary | SPOP/SPOE-Frame-Codec über Unix-Socket (Kompatibilitätsprofil). Verwendet `spop`-Crate für SPOP 2.0-Frame-Encoding/-Decoding. |
| HAProxy dynamisches Modul (Lua) | externes dynamisches Modul via haproxy-api + mlua | Rust-Shared-Library geladen via HAProxy Lua-API | Verwendet `haproxy-api`-Crate. **Vorsicht:** letzte Aktualisierung Juli 2025, Wartungsstand vor Produktivnutzung erneut prüfen. |
| HAProxy SPOA Hub Plugin | externes dynamisches Modul via haproxy-spoa-hub-plugin-api | Rust-Shared-Library geladen via haproxy-spoa-hub | Verwendet `haproxy-spoa-hub-plugin-api`-Crate. `abi_stable` für FFI-Grenze — `unsafe` an FFI-Grenze, muss geauditet werden. |
| HAProxy PROXY-Protokoll | externer Dienst/Sidecar | Rust-Binary | Verwendet `proxy-header`-Crate für PROXY v1/v2-Header-Parsing. Client-IP/Port-Extraktion vor der libModSecurity-Auswertung. |
| Envoy ext_proc | externer gRPC-Dienst | Rust-Binary (tonic) | ext_proc gRPC, eine Transaktion pro Stream |
| Envoy ext_authz | externer gRPC-Dienst | Rust-Binary (tonic) | ext_authz gRQ, Allow/Deny pro Request |
| Envoy nativer HTTP-Filter | nativer In-Host-Modul | Rust Dynamic Module via Envoy Dynamic Modules SDK | Envoy-Filterkette-Registrierung, decode/encode Header/Body |
| Traefik native UDS | WASM-Middleware + externer Engine-Dienst | Rust → WASM (http-wasm) + Rust-Binary | Traefik WASM-Plugin, MSE1-Frame-Codec über UDS, Peer-Cred-Prüfung |
| Traefik forwardAuth | externer HTTP-Dienst | Rust-Binary | HTTP forwardAuth-Endpunkt |
| lighttpd patched | nativer In-Host-Modul | `cdylib` + C-ABI-Exporte | lighttpd-Plugin-Handler, Request-/Response-Mapping |
| lighttpd stock | externer Sidecar | Rust-Binary | HTTP/1.1-Sidecar-Proxy zum lighttpd-Origin |

## HAProxy Crate-Evaluierung

Eine projekteigene Evaluierung von 11 HAProxy-bezogenen Rust-Crates wurde durchgeführt (ADR-005-Evaluierung). Die folgenden Crates wurden ausgewählt:

| Use Case | Crate | Version | Lizenz | Zweck |
|---|---|---|---|---|
| PROXY-Protokoll v1/v2 | `proxy-header` | 0.1.3 | MIT | PROXY-Header-Parsing für Client-IP/Port-Extraktion |
| SPOP/SPOE-Agent-Protokoll | `spop` | 0.15.0 | BSD-3-Clause | SPOP 2.0-Frame-Encoding/-Decoding für SPOA-Agent |
| HAProxy Lua API | `haproxy-api` | 0.9.0 | MIT | Dynamisches Rust-Modul via HAProxy Lua-API (Wartung: letzte Aktualisierung Juli 2025, vor Produktivnutzung erneut prüfen) |
| SPOA Hub Plugin API | `haproxy-spoa-hub-plugin-api` | 0.8.0 | Apache-2.0 | Dynamisch ladbares ModSecurity-Plugin für haproxy-spoa-hub |

### Explizit abgelehnte Crates

| Crate | Grund |
|---|---|
| `ha_proxy_protocol` | BSL-1.0-Lizenz (nicht OSI-Open-Source, nicht Apache-2.0-kompatibel), MSRV 1.91 > Workspace-MSRV 1.88 |
| `haprox-rs` | Multi-Lizenz inkl. EUPL-1.2 (Copyleft), yankte Versionen |
| `haproxy-config` | Seit April 2023 unverändert (verlassen), keine HAProxy 2.4+ bedingten Blöcke |
| `haproxy-stats` | Seit April 2022 unverändert (verlassen) |
| `haproxy-stats-socket` | Seit April 2022 unverändert, hängt von `haproxy-stats` ab |
| `libev-haproxy` | Neu (Dez 2026), nur 4 Downloads, führt `libev` C-Abhängigkeit ein, die nicht im Projekt-Stack ist |

### Native HTX-Integration

**Keine Crate verfügbar.** Die HAProxy-HTX-API ist eine interne C-API. Ein nativer HTX-Filter in Rust erfordert projekteigene C-ABI-FFI-Bindings gegen HAProxy-interne HTX-API (HTX-Blöcke, Header-Maps, Frontend-Status). Dies ist analog zu dem, was `modsecurity-rs` für libModSecurity tut, und muss als dünne, geauditierte FFI-Schicht pro Connector-Crate entwickelt werden.

### Neue transitive Abhängigkeiten (sicherheitsrelevant)

| Crate | Via | Sicherheitsprüfung erforderlich |
|---|---|---|
| `mlua` | `haproxy-api` | Ja — Lua C-API FFI-Grenze |
| `abi_stable` | `haproxy-spoa-hub-plugin-api` | Ja — kritisch für Shared-Library-FFI-Grenze |

Beide sind derzeit nicht in `Cargo.lock` vorhanden. Gemäß ADR-006 ("Keine zusätzlichen Crates ohne nachgewiesenen Nutzen") ist der Nutzen nachgewiesen (Use Cases 2 und 4), beide benötigen jedoch eine Supply-Chain-/Lizenzprüfung vor Aufnahme.

- **Native Module bevorzugt.** Wo ein Host native Module unterstützt
  (Apache, NGINX, HAProxy HTX, lighttpd gepatcht, Envoy via Dynamic Modules
  SDK), wird der Rust-Connector als natives Modul implementiert. Der Host-Build
  muss mit echtem Allow/Deny, vollständiger P1–P4-Phasenabdeckung,
  Audit-Verifikation und Regressionstests verifiziert werden.
- **Kein eigenes `unsafe` in projekteigenen Connector-Crates.** Native
  Host-Bindings, die `unsafe` erfordern (C-ABI-`extern "C"`-Exporte, Roh-
  Pointer-Behandlung über die Host-Grenze hinweg), liegen in einer dünnen,
  geprüften FFI-Schicht pro Connector-Crate und werden als begrenzte Ausnahme
  dokumentiert. Die Engine-Aufrufe erfolgen über `modsecurity-rs` (das sein
  eigenes `unsafe` besitzt).
- **Ein Engine-Besitzer pro Prozess und Connector-Identität** für die
  Audit-Ausgabe, konsistent mit dem prozessweiten `RwLock` von `modsecurity-rs`.
- **C-Referenzverhalten wird erhalten.** Jeder Rust-Port wird vor der Entfernung
  des C-Codes differentiell gegen die C-Implementierung getestet.
- **Sidecar- und gepatchte-native-Routen sind separate Produkte/Evidence-Pfade.**
  Ein Sidecar, der HTTP/1.1 weiterleitet, qualifiziert keinen nativen H2/H3-
  Connector.
- **Envoy ext_proc und ext_authz bleiben als Produktionsprofile** bis der
  native Envoy-HTTP-Filter über das Dynamic Modules SDK hinreichend qualifiziert
  ist.
- **Ersetzung des Traefik Go-Adapters.** Der vorhandene Go-Host-Adapter wird
  erst nach erfolgreicher Verifikation durch eine Rust-WASM-Middleware plus
  externen Rust-Engine-Dienst ersetzt (HTTP/UDS-Kommunikation, Allow/Deny,
  P1–P4, Audit).

## Alternativen

- **Alle Connectoren als externe Dienste:** Abgelehnt. Apache, NGINX und
  lighttpd gepatcht erwarten In-Host-Module via C-ABI; ein externer Dienst kann
  die Request-Verarbeitung nicht an den richtigen Hook-Punkten abfangen, ohne
  den Host zu ändern.
- **Alle Connectoren als native Module:** Abgelehnt. HAProxy SPOP, Traefik
  forwardAuth und Envoy ext_proc/ext_authz sind als externe Dienste konzipiert;
  sie in den Host-Build zu zwingen, erschwert Bereitstellung und Versionierung.
- **Traefik-native Middleware in Rust via WASM:** Angenommen als Zielpfad.
  Die Machbarkeit muss mit einem funktionierenden WASM-Plugin nachgewiesen
  werden, bevor der Go-Host-Adapter ersetzt wird.

## Konsequenzen

- Positiv: Jedes Profil behält seine tatsächliche Host-Integration; keine
  Host-Änderungen sind erforderlich, um den Rust-Connector zu übernehmen.
- Positiv: Die C-ABI-Grenze ist dünn und pro Connector geprüft; die Engine-
  Logik bleibt in sicherem Rust via `modsecurity-rs`.
- Negativ: Jedes native Modul benötigt eigene Host-ABI-Bindings und Build-
  Integration (Apache `apxs`, NGINX-Modul-Build, HAProxy-Staticlib, lighttpd-
  Modul-Build, Envoy Dynamic Modules SDK), was die Build-Matrix-Komplexität
  erhöht.
- Negativ: `unsafe` bleibt an der FFI-Grenze pro Connector; dies ist eine
  bewusste, dokumentierte Ausnahme, keine allgemeine Erlaubnis.

## Sicherheitsauswirkung

- Die C-ABI-Grenze ist eine Trust-Grenze: vom Host bereitgestellte Pointer,
  Puffergrößen und Header-Werte werden validiert, bevor sie an den Rust-Kern
  übergeben werden.
- Peer-Cred-Prüfungen (UDS-Socket-Besitz) werden für Sidecar- und UDS-Dienst-
  Profile beibehalten.
- Ein Engine-Besitzer pro Prozess verhindert Zustandsleckage zwischen
  Connectoren durch libModSecuritys prozessweiten Zustand (GeoIP, libxml2,
  curl-Teardown).
- Restrisiko: FFI-Fehler an der Host-Grenze (dangling Pointer, Pufferüberläufe
  in hostbereitgestellten Puffern) werden nicht durch Rusts Typsystem erkannt;
  jede Binding benötigt negative Tests für fehlerhafte Host-Eingaben.
- Envoy Dynamic Modules SDK: ABI-Kompatibilität und Sicherheitsbeschränkungen
  für untrusted traffic müssen geprüft werden, bevor der native Filter in die
  Produktion befördert wird.

## Test- und Evidence-Auswirkung

- Jedes Profil benötigt: Build-Prüfung, Config-Load-Prüfung, Unit/Contract-
  Tests, Host-Smoke-Test (Allow + Deny von außen), Audit-Treffer-Verifikation,
  P1–P4-Phase-Evidence (wo das Profil diese Phasen ausführt) und
  Differentialvergleich gegen die C-Referenz.
- Sidecar- und gepatchte-native-Evidence werden pro Profil getrennt gehalten.
- Kein Profil gilt als "ersetzt", bis sein Rust-Einstieg nachweislich in den
  Host eingebunden ist und der alte C-Einstieg entfernt ist.
- Envoy-nativer Filter: zusätzliche ABI-Kompatibilitäts- und Sicherheitsprüfung
  erforderlich vor Produktionsfreigabe.

## Betroffene Dokumentation

- `RUST_MIGRATION_PLAN.local.md` — pro-Profil-Ansatz und -Status vermerken.
- `RUST_MIGRATION_PROGRESS.md` — pro-Profil Adapter, Runtime-Binding und
  Host-Abnahme getrennt verfolgen.
- Connector-Dokumentation unter `connectors/<host>/README.md` / `.de.md` — die
  Rust-Integrationsmethode aktualisieren.
- `docs/architecture.md` / `.de.md` — die per-Profil-Topologie-Tabelle
  widerspiegeln.

---

*Dieser ADR wurde angenommen und leitet die Implementierung der nativen
Host-Bindings für alle Connector-Profile.*
