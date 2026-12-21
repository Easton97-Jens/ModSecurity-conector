# Gemeinsames Design

**Sprache:** [English](design.md) | Deutsch

Status: aktuelle Grenzreferenz für den Rust-Port

## Verbindlichkeit und Geltungsbereich

Diese Notiz fasst die Ownership-Grenze der connector-neutralen Schicht
zusammen. Diese Schicht war die Common-C-Bibliothek in `common/`. Sie wird
jetzt in das Rust-Crate [`modsecurity-core`](../../modsecurity-core)
portiert. Die verbindliche Produktquelle ist das
[Repository-Konzept](../../docs/repository-concept.de.md), und die aktuelle
Architekturquelle ist die [Architektur](../../docs/architecture.de.md). Diese
Notiz begründet keinen Runtime-, Production-Readiness- oder
Capability-Promotion-Claim.

Der [gemeinsame Transaktions- und Phasenvertrag](transaction-phase-contract.de.md)
ist die Autorität für quellengestützte P1--P4-Bedeutung, begrenzten Zustand,
Entscheidungsrichtlinie und alle zehn logischen Connectoridentitäten. Er
bindet den Rust-Port ebenso, wie er die C-Implementierung gebunden hat.

## Was `common/` noch enthält

C-Dateien mit vollständigem Port nach `modsecurity-core` sind entfernt
(letzter vollständiger C-Stand `f6804b6f`). `common/` enthält nur noch die
noch nicht vollständig portierten Einheiten als Vorlagen für den Port:

- Runtime-Kern, `runtime/msconnector_runtime.c`: teilweise portiert nach
  `modsecurity_core::runtime::connector_runtime`;
- MRC1-Response-Companion-Transport,
  `runtime/response_companion_transport.c`: noch nicht portiert;
- HTTP-Authorization-Service, `runtime/http_authorization_service.c`: noch
  nicht portiert.

Diese Dateien bauen nicht mehr, weil der Großteil der C-Bibliothek, gegen die
sie kompiliert wurden, entfernt ist. Eine Vorlage wird entfernt, wenn ihr Port
vollständig ist.

## Host-neutraler Vertrag

`common/` bleibt host-neutral, ebenso `modsecurity-core`. Die
connector-neutrale Schicht stellt Verträge und Implementierungen für
neutrale Lifecycle-Unterstützung, Konfiguration, Limits, Decisions, Events,
Logging/Redaction und Engine-nahe Helfer bereit. Sie darf keine
Host-SDK-Typen, Host-Hooks, Host-Filter, Hostobjekt-Lebensdauern,
Host-Konfigurationsregistrierung oder client-sichtbare Hostaktionen einbinden
oder von ihnen abhängen. `modsecurity-core` bleibt außerdem unabhängig von der
libModSecurity-Anbindung: Es steuert die Engine über den Trait `Ops`.

Hostspezifisches Mapping, Callback-Registrierung, hosteigene Allokation,
Commit-Semantik, Interventionsmaterialisierung, Build-Glue und Installation
gehören zu den Host-Connectoren: den Rust-Crates unter
`modsecurity-connectors/`, mit den früheren Connectoren in
`connectors/<name>/` als Vorlagen. Dorthin gehört auch die
`Ops`-Implementierung über `modsecurity-rs`. Ein Kern-Typ oder -Helfer ist
kein Nachweis, dass jeder Host eine Lifecycle-Phase oder eine Intervention
implementiert.

## Ownership-, Daten- und Interventionsgrenze

Der Hostadapter besitzt Requests, Responses, Buffer und Hostobjekte. Der Kern
akzeptiert nur validierte begrenzte Ansichten oder Kopien für den jeweiligen
Aufruf und darf über Callbacks hinweg keinen connector-eigenen vollständigen
Response-Body behalten. Er besitzt nur seine dokumentierte neutrale Runtime,
Rules, kopierte Konfiguration und Transaction-Metadaten; Connectoren behalten
Host-Cleanup und Exactly-once-Lifecycle-Verantwortung.

Der Kern kann eine angeforderte Decision und payload-sichere Metadaten
repräsentieren. Der Hostadapter bestimmt, ob und wie diese Decision zu einer
tatsächlichen client-sichtbaren Aktion wird, insbesondere nach Response-Commit.

## Ausgewählte Produktrouten

Die folgenden ausgewählten Produktrouten bezeichnen nur Ownership. Ein
Routenname, Source-Contract, Build oder Dokumentationscheck ist keine
Runtime-Evidence. Es sind die Routen der Vorlagen-Connectoren; die
Rust-Connectoren übernehmen sie.

| Connector | Ausgewählte Produktroute | Kompatibilitätsmaterial |
| --- | --- | --- |
| Apache | `native-httpd-module` | Keine ausgewählte Kompatibilitätsroute |
| NGINX | `native-nginx-http-module` | Keine ausgewählte Kompatibilitätsroute |
| HAProxy | `native-htx-filter` | `spoe-spop-agent` ist `compatibility_only` |
| Envoy | `ext_proc` | `ext_authz` ist `compatibility_only` |
| Traefik | `native-traefik-middleware` | `forwardAuth` ist `compatibility_only` |
| lighttpd | `patched-native-lighttpd` | kanonische Stock-Route ist `stock-lighttpd-sidecar`; native `stock-lighttpd` ist eine ausdrückliche P1/P3-Übersetzung (`compatibility_only`) |

`compatibility_only` bezeichnet Promotion/Evidence, keine Ausnahme vom
gemeinsamen Transaktionsvertrag. Soweit eine aktivierte Kompatibilitätsroute
Verkehr tragen kann, verwendet sie ihr aufgeführtes Vertragsprofil: Rohes SPOP
trägt P1/P2 direkt und benötigt für P3/P4 die native-HTX-Response-
Begleitkomponente; `ext_authz` ist `compatibility_only` und benötigt für P3/P4
seine Response-Begleitkomponente; `forwardAuth` ist `compatibility_only` und
benötigt für P3/P4 seine Response-Begleitkomponente. Die ausgewählte
Stock-lighttpd-Route ist das traffic-owning `stock-lighttpd-sidecar`: Ein
privates Sidecar mit wörtlichem Loopback und HTTP/1.1 besitzt einen begrenzten
Austausch und bildet P1--P4 direkt ab. Die unveränderte native Stock-Modulroute
bleibt eine ausdrückliche P1/P3-Kompatibilitätsübersetzung und niemals ein
stiller Fallback. Da ein Sidecar-Worker den vollständigen Austausch besitzt,
benötigt er keine prozessübergreifende Korrelation und kein TTL-Registry; die
getrennte Patched-Route bleibt eine eigene logische Lösung.
Nur die ausgewählte Produktroute besitzt den separaten Runtime-Evidence-Claim.

## Test- und Evidence-Grenze

Das Parent-Repository besitzt Produkt-Contracts, Connector-Seams, Build-Wiring
und hostspezifische Artefaktproduktion.
`modules/ModSecurity-test-Framework/` besitzt wiederverwendbare Cases, Runner,
Normalizer, Schemas und Report-Generierung. Ein zweiter wiederverwendbarer
Case-Katalog oder Normalizer gehört weder nach `common/` noch nach
`modsecurity-core`.

[Tests und Nachweise](../../docs/testing-and-evidence.de.md) definiert, was
jede Testebene belegen kann. Source-, Dokumentations- und Contract-Checks
schützen nur ihre angegebene Grenze; sie ersetzen weder ausgewählten
Hostverkehr noch kanonische run-scoped Evidence.

## Historisches Material

Die vollständige C-Bibliothek sowie frühere Entwurfs- und
Open-Connector-Smoke-Materialien bleiben über die Git-Historie verfügbar. Sie
sind kein aktueller Routen-, Build-, Runtime- oder Evidence-Guide.

## Verwandte Referenzen

- [Repository-Konzept](../../docs/repository-concept.de.md)
- [Architektur](../../docs/architecture.de.md)
- [ADR-003](../../docs/decisions/ADR-003-shared-p1-p4-lifecycle-semantics.de.md)
- [Tests und Nachweise](../../docs/testing-and-evidence.de.md)
- [`modsecurity-core`](../../modsecurity-core)
