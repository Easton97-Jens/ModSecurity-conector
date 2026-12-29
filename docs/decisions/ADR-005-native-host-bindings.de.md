# ADR-005: Native Host-Bindings und getrennte Dienstprofile

**Sprache:** [English](ADR-005-native-host-bindings.md) | Deutsch


## Umfangsänderung, 2026-12-29

HAProxy SPOP/SPOA wurde auf ausdrücklichen Nutzerwunsch entfernt. Neun Profile
bleiben; HAProxy HTX bleibt erhalten. Die unten beschriebene SPOP-Topologie,
ihre Kandidaten und Nachweise sind historisch und begründen kein aktuelles
Build-, Runtime- oder Abnahmeziel. Gemeinsame Phasensemantik und alle anderen
Profilanforderungen gelten weiterhin.

## ID

ADR-005

## Status

accepted

## Datum

2026-12-22

## Kontext

Angenommen ist die Zieltopologie; Host-Implementierung und vollständige Evaluierung bleiben offen.

Eigenen Connector-Code durch Rust ersetzen; externe Hosts und libModSecurity
bleiben erhalten. Native Integration wird bevorzugt, wenn die tatsächliche
Host-API erforderliches Request-/Response-Verhalten sicher erhalten kann. Eine
gebaute cdylib belegt weder Registrierung/Filter noch Lifecycle/Host-Abnahme.

Frühere Abhängigkeitsentscheidungen sind durch aktuelle Manifeste nicht belegt.
Ein Binding muss insbesondere nicht selbst eine cdylib sein; Vergleiche mit
MSRV 1.88 sind bei Workspace 1.90 veraltet. Lizenzbezeichner genau prüfen:
[BSL-1.0 bezeichnet die Boost Software License](https://spdx.org/licenses/BSL-1.0.html),
daher wird die frühere pauschale Nicht-Open-Source-Ablehnung anhand dieses
Bezeichners zurückgenommen. Kein vollständiger Lizenz-/Sicherheitsaudit bestätigt.

## Entscheidung

Die zehn Pflichtprofile bleiben getrennt. Zusätzliche Lua-/Hub-/native Envoy-
Experimente ersetzen sie erst nach nachgewiesener Gleichwertigkeit.

| Profil | Verbindliches Ziel | Aktuelle Grenze |
| --- | --- | --- |
| Apache | Native Rust-cdylib; echtes Modul, Hooks, Input-/Output-Filter, APR-Besitz und MPM/Reload | Echtes Modul/APR/Filter, begrenztes Prefork-H1 mit Directory-/Location-Fragmenten; Thread-MPMs und .htaccess-Unterstützung offen |
| NGINX | Natives dynamisches Rust-Modul; Konfiguration, Access/Header/Body/Log, Pools und Worker | Offizielle ngx-Bindings, echter Deskriptor/Filter, asynchroner Body und Pool-/Worker-Lifecycle; begrenzte H1-Nachweise. Volle Versions-/Protokoll-/Fehler-/Differentialabnahme offen |
| HAProxy HTX | Nativer Rust-Filter gegen passendes internes HAProxy-ABI/Build | Companion-/Direkt-Callbacks mit generiertem ABI und einem ursprünglichen Core-Owner; begrenzter HTTP/1-Nachweis, vollständige Betriebs-/Protokoll-/Worker-Abnahme bleibt erforderlich |
| HAProxy SPOE/SPOP | Externer Rust-SPOP-Agent und nativer Response-Observer | Gemeinsame Runtime und MRC1 auf ursprünglichem Kontext; begrenzter echter HTTP/1-Host-/SDK-/Originalevent-Nachweis, vollständige Betriebs-/Protokoll-/Worker-Parität bleibt erforderlich |
| Envoy ext_proc | Externer Rust-gRPC-Verarbeitungsdienst | Gemeinsame Runtime und kanonisches direktes Programm; begrenzte tatsächliche TLS/H1/gRPC/SDK- und unveränderte alte YAML-Fälle bestehen auf Stable/MSRV. Vollständige Protokoll-/Fehler-/Worker-Abnahme bleibt offen |
| Envoy ext_authz | Rust-Autorisierung mit verpflichtendem Response-Observer | Gemeinsame Runtime, gRPC und ausdrückliches privates HTTP/UDS erhalten ursprünglichen Core-Besitz von P1/P2 bis P3/P4; begrenzte tatsächliche Host-/SDK-/Altfälle-Nachweise bestehen. Vollabnahme bleibt offen |
| Traefik native UDS | Rust-Ersatz der Go-Middleware plus externe native Engine | MSE1-CLI mit gemeinsamer Runtime/native Komponentenprüfungen bestehen; Go-Middleware nicht ersetzt |
| Traefik forwardAuth | Rust-HTTP-Autorisierung mit erhaltener Response-Inspektion | Tatsächlicher Rust-Dienst/Go-Peer und ursprüngliche native Lifecycle-Nachweise; vollständige Traefik-Host-/Konfigurations-/Protokoll-/Fehler-/Lastabnahme bleibt offen |
| lighttpd patched | Natives Rust-Plugin gegen ausgewählten gepatchten Host | Echte Rust-Hooks/Core-P1-P5 gegen unverändertes externes gepatchtes 1.4.85-SDK; begrenztes H1/native Startkontrollen bestehen, vollständige Protokoll-/Worker-/Versions-/Betriebsabnahme bleibt offen |
| lighttpd stock | Externer Rust-Sidecar für unveränderten Host | Gemeinsame Runtime/CLI, privater Request-Spool, fortlaufende Response/beobachtete Schreibvorgänge; begrenzter tatsächlicher Stock 1.4.85-H1/SDK-Nachweis. Loopback belegt keine geschützte Platzierung; volle Host-/Differenz-/Fehler-/Last-/Mehrkernabnahme offen |

Engine-Zugriffe bleiben hinter modsecurity-rs. Core bleibt sicheres Rust;
notwendige Host-ABI-Operationen benötigen eine schmale geprüfte FFI-Grenze mit
Pointer-/Längenprüfung, expliziten Lebenszeiten und ohne Unwinding über C.
Keine ungeprüften Thread-Traits und kein erzwungenes Tokio in nativen Host-
Event-Loops. Siehe ADR-007.

## Prüfung der Primärreferenzen

NGINX verwendet jetzt ngx 0.5.1 und die in Cargo.toml gebundene offizielle
nginx-sys-Generatoraktualisierung; siehe zweisprachigen Crate-Leitfaden. Weitere
Beobachtungen stützen die Evaluierung und bestätigen nicht jeden Kandidaten oder
die vollständige Host-/Profilabnahme.

- [apache-rs](https://github.com/studersi/apache-rs) liefert Apache-FFI und
  ladbare Modulbeispiele; Ablehnung wegen fehlender eigener cdylib war falsch.
  [apr-rs](https://github.com/jelmer/apr-rs) liefert APR-Pool-/I/O-Abstraktionen.
  Vor Auswahl prüfen, wie Wrapper Host-Pools leihen und prozessweiten APR-
  Lifecycle unangetastet lassen.
- [ngx-rust](https://github.com/nginx/ngx-rust) ist bevorzugte NGINX-Referenz.
  Beispiele bauen dynamische Module; optionale Async-Unterstützung verwendet
  die NGINX-Event-Loop. Vendored Builds helfen CI, Deployment benötigt passende
  Quellen/Konfiguration/Patches. Der [nginx-acme-Build](https://github.com/nginx/nginx-acme#building)
  zeigt Cargo-/NGINX-Buildintegration. Das ist keine WAF-Filterimplementierung
  oder ABI-Garantie für alle Versionen.
- [haproxy-api](https://github.com/khvzak/haproxy-api-rs) stellt die HAProxy-
  Lua-API mit Filterbeispielen bereit. Der Async-Pfad startet Tokio und muss
  ausdrücklich bewertet werden. [spop](https://github.com/nbari/spop) implementiert
  SPOP-Parsing; Vergleichskandidat für den vorhandenen Codec, keine aktuell
  übernommene Abhängigkeit. PROXY-Parser liefern Verbindungsmetadaten statt SPOE.
- Die [GitLab-Seite des SPOA-Hub](https://gitlab.com/haproxy-haptic/haproxy-spoa-hub)
  ist ein lesender Mirror mit Verweis auf das aktive GitHub-Projekt. Ein Hub-
  Plugin lädt der externe Hub, nicht HAProxy direkt. Lua, HTX und Hub bleiben
  in Tests und Status getrennt.
- Envoys [passendes offizielles Rust-SDK](https://github.com/envoyproxy/envoy/tree/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust) besteht unveränderte Default-Bibliotheksprüfungen auf tatsächlichem Rust 1.90/Stable; siehe [ADR-006](ADR-006-rust-library-selection.de.md). Die [Sicherheitsdokumentation der gewählten Version](https://www.envoyproxy.io/docs/envoy/v1.40.2/intro/arch_overview/advanced/dynamic_modules) beschreibt voll vertrauenswürdige Module mit Envoys Prozessrechten. Diese Migration beschränkt native Versuche auf vertrauenswürdigen kontrollierten Traffic; externe gRPC-Produktionsziele bleiben erforderlich. Die zusätzliche ABI-/Ladeuntersuchung des offiziellen Beispiels besteht 16 HTTP/sechs Startablehnungen auf beiden Compilern ohne native WAF-Transaktionen; weitere native WAF-Anbindung ist optionale Arbeit und dadurch nicht erledigt.
- [Traefiks WASM-Beispiel](https://github.com/traefik/plugindemowasm) und
  [http-wasm-guest](https://github.com/blndfsk/http-wasm-guest) belegen einen zu
  evaluierenden Rust-Guest-Pfad. Host-ABI, Chunk-/Body-Verhalten und tatsächliches
  ausgehendes HTTP/UDS vor einem Ersatz prüfen. Der WASM-Guest kann die native
  Engine nicht linken; vorhandenes hostseitiges MSE1/UDS belegt keine Guest-I/O.
- lighttpd benötigt passende Plugin-Hooks/-Strukturen und Lifecycle-Prüfung.
  bindgen ist Deklarationskandidat; rustix/Hyper/http-body dienen tatsächlichem
  OS-/Proxy-Bedarf, ersetzen native Hooks nicht automatisch.

## Offener Kandidatenkatalog

Vor Annahme/Ablehnung konkrete Version, Lizenztext, MSRV, Wartung,
Abhängigkeiten, Advisories und benötigtes API-Verhalten prüfen (ADR-006):

- Apache: apache-rs, apr, apr-sys, bindgen, misc-conf.
- NGINX: ngx, nginx-sys, nginx-src, nginx-config, nginx-lint-parser,
  nginx-discovery, rsnx.
- HAProxy: haproxy-api, haproxy-config, haproxy-protocol,
  haproxy-spoa-hub-plugin-api, spop, libev-haproxy, haproxy-stats,
  haproxy-stats-socket, ha_proxy_protocol, haprox-rs, proxy-header,
  haproxy-brotli, haproxy-geoip2, mlua, ppp.
- Envoy: envoy_extproc_sdk, envoy_http, envoy-types, chio-envoy-ext-authz,
  ext-proc-http-bridge, envoy-dynamic-modules-rust-sdk, envoy-grpc-ext-proc,
  envoy-ext-proc-stubs, envoy-dummy-stats, evoxy-abi, xds-api, xfcc-parser,
  proxy-wasm, envoy-sdk und offizielles revisionsgebundenes SDK.
  Aufruferentscheidungen und Compiler-Nachweise des offiziellen SDK stehen in
  [ADR-006](ADR-006-rust-library-selection.de.md); zusätzliche ABI-/Host-Untersuchung des offiziellen Beispiels ist jetzt begrenzt geprüft; sie ersetzt nicht die erforderlichen externen Dienste.
- Traefik: http-wasm-guest und tatsächliche Host-Kommunikations-APIs.
- lighttpd: bindgen, rustix, hyper, hyper-util, pingora-proxy, http-body,
  http-body-util.

## Alternativen

Ein Sidecar für alle Profile änderte native Topologien; native Module für alle Profile änderten externe Dienstrouten. Alle Kandidaten hinzuzufügen belegt kein API-Verhalten. Gegen den konkreten Host-Vertrag evaluieren.

## Konsequenzen

Jedes Profil benötigt echten Host, Konfiguration/Start, Allow/Deny und unterstützte
Redirect-/Phasenfunktionen, Streaming/Limits/Spätaktionen, Audit-Korrelation,
Cancel/Timeout, Parallelität, Reload/Shutdown und Cleanup. H1/H2/H3 sind getrennte
Dimensionen. Exakte Referenzen für Differentialtests erhalten; C/Go nicht nach
einem Build entfernen. Bibliotheks-/Socket-Tests ersetzen keine Host-Abnahme.
Vollständige Evaluierung und Abnahme aller Profile bleiben offen.

## Sicherheitsauswirkung

Private IPC, begrenzte Zustände und explizite native Lebenszeiten erhalten. Host-Pointer, Unwinding, Thread-Affinität und Teardown vor Freigabe prüfen. Die dokumentierte Vertrauensgrenze experimenteller Envoy-Module bleibt bestehen.

## Test- und Nachweiswirkung

Obige Abnahmedimensionen pro tatsächlicher Host-/Profil-/Artefaktkombination prüfen. Build-, Konfigurations-, Bibliotheks-, Protokoll- und Host-Nachweise trennen.

## Betroffene Dokumentation

Zweisprachige Architektur-/Connector-Dokumentation, lokale Migration und [aktueller Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Apache-Nachtrag 2026-12-22: apache-rs 0.0.4 wurde anhand seines aktuellen
Buildscripts evaluiert: feste /usr/include/apache2- und APR-Pfade sowie
bindgen 0.69.4 passen nicht zur expliziten externen SDK-Auswahl. Deshalb erzeugt
bindgen 0.73.2 Deklarationen direkt aus den APXS-Headern. APR-Lebenszeiten bleiben
beim Host; ein Pool-Cleanup besitzt jeden Rust-Kontext. Eigenständige apr/apr-sys-
Owner werden nicht zusätzlich eingeführt. Begrenztes Prefork-H1 ist beobachtet;
Directory-/Location-Vererbung und requesteigene Merges der im Master vorbereiteten
Regelfragmente/Event-Handles sind beobachtet. Generierte Deklarationen umfassen
auch Apaches ausdrückliche NOT_IN_HTACCESS-Kontextprüfung. Thread-MPMs und
dynamische .htaccess-Policies werden bis zum jeweiligen Port abgewiesen.

## Traefik-Host-API-Beobachtung, 2026-12-24

Das tatsächliche offizielle Traefik-3.8.3-Programm, Release-Commit
`c2f95b0c01003af5c1807f2fe7d1ab75948b8de0`, lädt einen Rust-
`http-wasm-guest 1.2.0`-Preview1-Gast mit Rust 1.90 und Stable 1.100.1.
Seine WasmEdgeV2-Socket-Imports unterstützen die beobachteten Unix- und Loopback-
TCP-Austausche. Acht echte Host-Instanzen über beide Compiler bestehen 40 HTTP-
Prüfungen, 64 ausgehende Callback-Versuche und 16 beabsichtigte 502-Peerfehler-
Kontrollen. Kernel-Unix-Peeridentität oder verbundener TCP-Host-FD, Binärdaten,
eine absolute Gastfrist von 500 ms, physischer HTTP-Abschluss, frischer Startkontext-
Preflight und normales Host-/Fixture-Cleanup sind unabhängig geprüft.

Die wiederverwendbare Framework-Lane nennt diese Belege
`sdk_host_api_investigation`: Die native Engine wird nicht ausgeführt, native
Transaktionen/Ereignisse sind null. Die Unix-/TCP-Echo-Fixture belegt keine MSE1-
Semantik und ersetzt keine Go-Middleware. Native libModSecurity bleibt außerhalb
von Wasm und muss weiterhin über Rust-Runtime und modsecurity-rs erreicht werden.

Traefiks gewähltes `http-wasm-host-go 0.7.0` puffert die vollständige Antwort vor
dem bodylesenden Antwortcallback. Im ungepufferten Probeversuch erhält der Client
den ersten Prefix vor Origin-EOS, während der Gast bewusst keinen Antwortbody
liest. Die gepufferte Variante liest den exakten vollständigen Body und hält
diesen Prefix bis Origin-EOS zurück. Keine der Beobachtungen belegt inkrementelle
Antwortbody-Prüfung, eine Meldung des physischen Abschlusses an die native
Transaktion oder vollständige P3/P4-/Late-Action-Parität. Die endgültige Rust-
Middleware und ihr Antwortbegleiter-/Lebenszyklusvertrag brauchen Implementierung
und passende Host-Abnahme vor Ablösung einer Go-Referenz. Siehe
[ADR-006](ADR-006-rust-library-selection.de.md#traefik-wasm-kandidaten-2026-12-24).
