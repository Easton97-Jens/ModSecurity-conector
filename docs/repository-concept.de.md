# Repository-Konzept

**Sprache:** [English](repository-concept.md) | Deutsch

Diese Seite definiert die Zielarchitektur und erhält datierte
Prüfbeobachtungen. Historische Run-Labels und das untenstehende Inventar zur
Testplatzierung sind weder ein Live-Statusbericht noch die aktuelle
Standard-Testauswahl. Für den aktuellen Build und die Tests
[Tests und Nachweise](testing-and-evidence.de.md) und die
[Build-Anleitung](build/README.de.md) lesen.

**Rust-Migration.** Das Produkt wird in Rust neu geschrieben. Das Konzept
dieser Seite (Produktvision, Grenzen, Lifecycle, Ownership, Profile,
Konfigurationssemantik, Security-Modell) ist das Ziel dieser Neuschreibung und
gilt unverändert. Die Implementierungsnamen bilden sich so ab: Die Rolle von
`common/` geht auf das Crate `modsecurity-core` über; `common/` enthält nur noch
die noch nicht vollständig portierten C-Einheiten als Vorlagen. Die
libModSecurity-Anbindung ist das Crate `modsecurity-rs`. Jeder Host-Connector
wird ein Crate unter `modsecurity-connectors/`, mit dem früheren
C/Go-Connector in `connectors/<name>/` als Vorlage. Wo diese Seite C- oder
Go-Details nennt (APR-Pools, CGo-Slices, Header-Dateien), beschreibt sie diese
Vorlagen. Den aktuellen Stand beschreibt die
[Architektur](architecture.de.md).

## Verbindlichkeit, Geltungsbereich und Claim-Disziplin

Dieses Dokument ist das verbindliche Zielkonzept für das Produkt-Monorepo. Es
definiert, wie die sechs Connector-Produkte, ihre zehn logischen
Connector-Profile, der gemeinsame Produktvertrag und das unabhängige
Test-Framework zusammengehören. Es ergänzt, ersetzt aber nicht, die aktuelle
[Architektur](architecture.de.md), die Connector-Guides,
Konfigurationsreferenzen und Evidence-Berichte. Wenn diese Quellen einander
widersprechen, sind relevanter Code, Tests, aktuelle Evidence und angenommene
Entscheidungen abzugleichen; der Widerspruch ist sichtbar zu machen statt
stillschweigend einen Claim zu wählen.

Das Konzept umfasst Apache, NGINX, HAProxy, Envoy, Traefik und lighttpd. Ihre
sechs Hostintegrationen tragen zehn getrennt bewertete logische Profile, wie
sie der gemeinsame Transaktions- und Phasenvertrag benennt. Es ist kein Claim
über Production Readiness, Production Hardening, CRS-Vollständigkeit,
vollständiges HTTP/2/HTTP/3, vollständige Matrix oder Strict-Post-Commit-
Enforcement.

### Claim-Labels

Die folgenden Labels sind in diesem Dokument und in künftigen Entscheidungen
zu verwenden. Ein Label beschreibt die Stärke und den Scope der zitierten
Repository-Evidence; es erweitert niemals einen Claim über diese Evidence
hinaus.

| Label | Bedeutung | Verbotene Folgerung |
| --- | --- | --- |
| `verified` | Direkt durch untersuchtes Source-/Contract-Material oder durch einen ausdrücklich abgegrenzten kanonischen Evidence-Record mit Profil und Run-ID belegt. | Production Readiness oder Abdeckung außerhalb des zitierten Scopes. |
| `documented_not_runtime_verified` | Durch Prosa, Konfiguration, Metadaten oder einen generierten/informativen Record dokumentiert, ohne passende aktuelle Runtime-Evidence für das genannte Verhalten. | Eine Capability-Deklaration, einen Build oder ein Konfigurationsladen als PASS behandeln. |
| `compatibility_only` | Beibehaltener alternativer oder historischer Pfad, dessen Semantik und Evidence den ausgewählten Pfad nicht ersetzen. | Ihn als P1--P4-Evidence des ausgewählten Pfads umetikettieren. |
| `unknown` | Das untersuchte Repository-Material belegt den Fakt oder den aktuellen Promotion-Status nicht. | Hostverhalten, Ownership oder Readiness erraten. |
| `out_of_scope` | Bewusst außerhalb des ausgewählten Hostfamilien-HTTP/1.1-Kerns, eines benannten logischen Profils oder dieser Dokumentationsänderung. | Ihn ohne getrennte Arbeit als unsupported, implementiert oder verified bezeichnen. |

### Quellenhierarchie und Evidence-Grenze

| Quellenklasse | Verbindlichkeit für dieses Konzept | Aktueller Status |
| --- | --- | --- |
| Produkt-Source, eingecheckte Contracts und fokussierte Tests | Implementierungs-Ownership, Lifecycle-Invarianten und Build-/Contract-Verhalten. | `verified` für den zitierten Source-Contract; für sich kein Runtime-Nachweis. |
| Aktuelle Architektur und Connector-Guides | Aktueller ausgewählter Pfad und dokumentierte Grenze. | `verified` als Dokumentationsstruktur; Runtime-Claims benötigen weiterhin Run-Evidence. |
| `make test-rust` und der Workflow `test-rust` | Aktueller Testnachweis des Rust-Workspace. Noch ist kein Host-Connector funktionsfähig, daher steht jeder Connector-Runtime-Status auf `NOT EXECUTED`. | `unknown` für jeden Runtime-Status, bis ein neuer Lauf seine Evidenz-Revision festhält; niemals ein Production-Claim. |
| `connectors/*/capabilities.json` und generierte Capability-Kataloge | Capability- und Source-Grenzen-Deklarationen. | `documented_not_runtime_verified`; allein niemals Runtime-Promotion. |
| `reports/testing/generated/` | Generatorverwaltete Berichtssnapshots. | `unknown` für aktuelle Promotion, wenn Report-Freshness `stale`, `skipped` oder `skipped_stale_input` meldet. |
| `.codex/context/` und lokales `AGENTS.md` | Lokale Arbeitsunterstützung und Codex-Anweisungen. | Als versionierte Produktquelle `out_of_scope`; sie ersetzen dieses Konzept nicht. |

## Produktvision und ausdrückliche Nichtziele

Das Repository ist ein Produkt-Monorepo für libmodsecurity-basierte
Connector-Produkte. Es löst das gemeinsame Produktproblem, einen gemeinsamen
ModSecurity-Transaktionsvertrag auf sechs verschiedene HTTP-Server- oder
Proxy-Host-APIs anzuwenden und dabei hostspezifische Hooks, Filter, Services,
Middleware, Konfiguration, Build, Packaging, Installation und
client-sichtbare Aktionen beim zuständigen Adapter zu halten. Eine Hostfamilie
kann mehr als ein logisches Profil bereitstellen; Companion- und Observer-
Routen bleiben in Source- und Evidence-Claims von ihrer direkten Hostroute
getrennt.

libmodsecurity stellt Rule Engine und transaktionsnahe Operationen bereit. Es
stellt für dieses Repository kein Apache-Modul, NGINX-Modul, HAProxy-Filter,
Envoy-External-Processor, Traefik-Middleware oder lighttpd-Modul bereit. Die
Connector-Crates und der connector-neutrale Kern (`modsecurity-core`) mappen
begrenzte Hostdaten auf die Engine und mappen eine
Engine-Interventionsanforderung zurück auf eine Hostaktion.

Das Framework-Submodul besitzt die gesamte Testimplementierung einschließlich connector-spezifischer Tests, Fixtures, nativer Programme, Testadapter, Provisionierung, Auswahl, Orchestrierung, Nachweiswerkzeuge und Reports. Der Parent besitzt produktiven Code, Konfiguration, Build und Auslieferung sowie kleine Einstiege zum gepinnten Framework. Produktive Ereignisproduzenten bleiben Produktcode; Testerfassung und Normalisierung gehören ins Framework.

Dieses Repository ist keine zweite allgemeine Testplattform, kein Ersatz für
libmodsecurity, keine universelle Host-ABI, kein Ablageort für generierte
Runtime-Ausgabe und keine Garantie, dass jeder Host, jedes Protokoll, jedes
Regelwerk, jede Konfiguration oder jeder Late-Intervention-Modus in Production
unterstützt wird.

## Monorepo-Grenze und Änderungsrouting

Die Grenze ist absichtlich einfach:

```text
Parent repository:
How is the product built and attached to the selected host?

Framework repository:
How is the product checked for correct, secure, and consistent behavior?
```

| Grenze | Owner und Inhalte | Besitzt nicht | Änderungsziel |
| --- | --- | --- | --- |
| Parent-Repository | Rust-Workspace (`modsecurity-rs`, `modsecurity-core`, `modsecurity-connectors/`), die C-Vorlagen in `common/` und `connectors/`, Produkt-Build/-Konfiguration/-Abhängigkeiten, Installation, Packaging, Deployment und kleine Make-/CI-Einstiege zum gepinnten Framework. | Tests, Fixtures, Test-Harnesses, Inventar, Nachweisverarbeitung oder Testreport-Generatoren. | Dieses Repository. |
| `modules/ModSecurity-test-Framework` | Sämtliche Tests und Testinfrastruktur einschließlich connector-spezifischer Fälle/Adapter, Native-/Go-/Compile-Tests, Fixtures, Provisionierung, Auswahl, Ausführung, Validierung und Reports. | Produktimplementierung, produktive Hostkonfiguration oder Promotion ohne beobachtete Nachweise. | Eigenständiges Framework-Repository und Change Record. |
| Externe Host- und ModSecurity-Quellen | Gepinnte oder ausgewählte Upstream-Host-/Engine-Inputs, Lizenzen, Provenance und externe Runtime-Abhängigkeiten. | Parent-Produkt-Source-Ownership, sofern nicht mit expliziter Attribution importiert. | Der relevante externe Source-Prozess und Parent-Provenance-Records. |
| Externe Build-, Cache-, Runtime-, Log- und Evidence-Roots | Invocation-lokale Ausgaben, ausgewählt durch dokumentierte Variablen wie `BUILD_ROOT`, `EVIDENCE_ROOT` und `VERIFIED_RUN_ROOT`. | Versionierter Source, Secrets oder dauerhafte Produktdokumentation. | Außerhalb beider Checkouts. |
| Generierte Reports und Inventare | Generator-eigene Ausgabe unter Pfaden wie `reports/testing/generated/`. | Manuelle Korrekturen oder neue Runtime-Ergebnisse. | Ihr Generator-/Source-Contract, niemals eine Handeingabe. |
| Manuell gepflegte Dokumentation und Change Records | Bilinguale Produktanleitung, Entscheidungen, aktuelle Report-Zusammenfassungen und Traceability. | Rohe Payloads, Secrets oder einen Ersatz für generierte Evidence. | Dieses Repository mit englisch-deutschen Begleitfassungen. |

Eine connector-neutrale Produktregel gehört nur dann nach `modsecurity-core`,
wenn sie ohne Host-SDK und ohne direkte libModSecurity-Anbindung kompiliert und
funktioniert. Eine Host-API-Aktion, Hostobjektlebensdauer, Host-Config-Parser,
Build-/Packaging-Verhalten, ein hostspezifischer Runtime-Seam oder die
`Ops`-Implementierung über `modsecurity-rs` gehört in das Crate des Hosts unter
`modsecurity-connectors/`.
Wiederverwendbare Cases, Normalizer, Runner oder Schemas gehören in das
Framework. Sämtliche Tests von Produkt-Build, Konfiguration, Artefakten, Pfaden, Security und Adapterverhalten gehören ins Framework; der Parent behält produktive Verträge und kleine gepinnte Einstiege.

## Komponenten- und Abhängigkeitsmodell

Das Ziel ist ein gemeinsamer Produktvertrag mit hostspezifischen Adaptern,
nicht sechs unabhängige Produkte mit demselben Namen.

```text
                         +-------------------------------+
                         | modsecurity-core              |
                         | neutral types, lifecycle,     |
                         | limits, decisions, redaction  |
                         +---------------+---------------+
                                         ^
                                         |
        +----------------+---------------+---------------+----------------+
        |                |               |               |                |
      apache           nginx          haproxy      engvoyext_proc        ...
   (crates under modsecurity-connectors/; each implements Ops over modsecurity-rs)
        |                |               |               |                |
        +----------------+---------------+---------------+----------------+
                         |                               |
              selected host API / service      modsecurity-rs -> libModSecurity

 Parent product build, configuration, and productive event producers
                                         |
                                         v
 Framework all tests/adapters, capture, normalization, validation, and reports
```

Die Zeilen `connectors/<name>/` beschreiben die Vorlagen-Connectoren. Jedes
Rust-Crate unter `modsecurity-connectors/` übernimmt dieselbe Verantwortung und
dieselbe verbotene Kopplung, mit `modsecurity-core` anstelle von `common/` und
`modsecurity-rs` anstelle der direkten libmodsecurity-Aufrufe.

| Komponente | Verantwortung | Zulässige Abhängigkeiten | Verbotene Kopplung |
| --- | --- | --- | --- |
| `modsecurity-core` | Host-neutrale Contracts, Runtime-Unterstützung, Lifecycle-Phasen, Limits, Decision-/Event-Shapes, Logging/Redaction, Mapper-Contracts und die Engine-Hülle über den Trait `Ops`. | Die Rust-Standardbibliothek und `log`. | Host-SDK-Objekte, Host-Hooks, Filter-Registrierung, Host-Buffer-Ownership, hostspezifische Late-Action oder eine direkte libModSecurity-Anbindung. |
| `modsecurity-rs` | Sichere Anbindung an libModSecurity 3.0.18 oder neuer, mit einem reinen Rust-Mock-Backend für Tests. | libModSecurity. | Host- oder Connector-Logik. |
| `modsecurity-connectors/<name>` | Eine Host-Integration: Hooks/Filter/Services/Middleware, Host-Mapping und -Konfiguration, Aktionen, Build-/Packaging-Inputs und die `Ops`-Implementierung über `modsecurity-rs`. | `modsecurity-core`, `modsecurity-rs`, die ausgewählte Host-API. | Annahmen über APIs anderer Hosts oder ein duplizierter Shared Contract. |
| `common/` | C-Vorlagen der noch nicht vollständig portierten Einheiten. | Keine; sie werden nicht gebaut. | Nutzung als Build-Input. |
| `connectors/apache/` | Apache-Modul, APR-/Request-Pool-Handling, Hooks/Filter, Apache-Konfiguration, APXS-Build, Packaging-/Installationsinputs und Apache-Seam. | `common/`, libmodsecurity, Apache-/APR-APIs, Parent-Build/-Konfiguration. | Annahmen über NGINX-/HAProxy-/Envoy-/Traefik-/lighttpd-APIs oder einen duplizierten Shared Contract. |
| `connectors/nginx/` | NGINX-HTTP-Modul, Request-/Location-Konfiguration, Filter-/Access-Wiring, NGINX-Pools, Build- und Installationsinputs. | `common/`, libmodsecurity, NGINX-APIs, Parent-Build/-Konfiguration. | Apache-Ausdruckssemantik, andere Host-SDKs oder gehaltene Host-Buffer in Common. |
| `connectors/haproxy/` | Native HTX-Overlay/-Filter, HAProxy-Mapping, Konfiguration, Build-/Harness-Seam und getrenntes historisches SPOP-Material. | `common/`, libmodsecurity, HAProxy-HTX-APIs, Parent-Build/-Konfiguration. | `spoe-spop-agent` als nativen HTX-Produktpfad behandeln. |
| `connectors/envoy/` | Envoy-`ext_proc`-Service, Protocol-Mapping, generiertes Host-Konfigurationsmaterial, Build-/Harness-Seam und `ext_authz`-Compatibility-Material. | `common/`, libmodsecurity, Envoy-/gRPC-/Go-Interfaces, Parent-Build/-Konfiguration. | `ext_authz` als Response-Phasen-Evidence für `ext_proc` behandeln. |
| `connectors/traefik/` | Native Middleware, lokale UDS-Engine-Service-Client-/Server-Grenze, Traefik-Konfigurations-/Build-Seam und `forwardAuth`-Compatibility-Material. | `common/`, libmodsecurity, Go- und Traefik-Plugin-Interfaces, Parent-Build/-Konfiguration. | `forwardAuth` als Response-Phasen-Evidence für native Middleware behandeln. |
| `connectors/lighttpd/` | Kanonisches traffic-owning Stock-Sidecar, separate gepatchte native lighttpd-Modul-/Mapper-Grenze, Konfigurations-/Build-Seam und behaltenes natives Stock-/Legacy-Kompatibilitätsmaterial. | `common/`, libmodsecurity, ausgewählte lighttpd-APIs, Parent-Build/-Konfiguration. | Stock-Sidecar- und patched-native-Evidence als austauschbar behandeln oder die native Stock-Übersetzung als Fallback behandeln. |
| `ci/` | Produktwartung, Build-/Auslieferungsunterstützung und kleine authentifizierte Framework-Einstiege. | Testorchestrierung, Fixtures, Collectors oder Testvalidatoren. | Produktcode und exakte gepinnte Framework-Schnittstellen. |
| Framework `connector_suite/` | Bisherige Parent-Tests, Testinfrastruktur, Inventar und connector-spezifische Adapter. | Produktive Runtime-Abhängigkeiten. | Explizite `TEST_ROOT`, `CONNECTOR_ROOT`, Revision, Profil und externe Ausgabeorte. |
| `reports/` | Aktuelle manuell gepflegte Reports, Change Records, generierte Report-Orte und quellenbasierte Inventare. | Source-Contracts und Framework-Generatoren. | Manuelle Änderung generierter Ausgaben oder Speicherung roher Payloads/Secrets. |
| Framework-Submodul | Gesamter Testumfang und Infrastruktur einschließlich hostspezifischer Testmechanik. | Produktiver Parent-Code/-Build/-Auslieferung. | Explizite Produkteingaben und unabhängig validierte Nachweise. |

## Connector-Vertrag und fertiges Produkt

Jedes Verzeichnis `connectors/<name>/` ist der hostspezifische Produktadapter.
Es muss gemeinsame Regeln adaptieren; es darf gemeinsame Lifecycle-, Limit-,
Decision-, Logging-/Redaction-, Error- oder Ownership-Semantik nicht
unabhängig neu erfinden. Source, Build, Konfiguration, Packaging, Installation,
Dokumentation und ein Framework-naher Ausführungsseam definieren gemeinsam das
Produkt für diesen Host.

| Anforderung an das fertige Produkt | Erforderliche Bedeutung | Evidence-Grenze |
| --- | --- | --- |
| Reproduzierbarer Build | Ein dokumentiertes Target kann den ausgewählten Connector mit seinen deklarierten Inputs bauen. | Ein Build ist kein Host-Traffic-Nachweis. |
| Dokumentierte Abhängigkeiten | Host, libmodsecurity, Toolchain und externe Roots sind ohne Secret- oder Workstation-Annahmen benannt. | Discovery ist kein Runtime-Ergebnis. |
| Dokumentierte Installation und Packaging | Der hostspezifische Load-/Installationspfad ist explizit. | Installationstext ist kein Installed-Host-Claim. |
| Versionierte Konfiguration | Ausgewählte Host- und Common-/Engine-Inputs sind versioniert und referenziert. | Eine Konfigurationsdatei ist kein Capability-Ergebnis. |
| Vollständige Host-Anbindung | Die ausgewählte Hostintegration besitzt Hooks, Filter/Service/Middleware, Mapper und Action-Pfad. | Source-Präsenz ist kein Lifecycle-PASS. |
| P1--P4-Lifecycle im unterstützten Scope | Der Host mappt nur den dokumentierten Phasen-Scope und EOS-/Commit-Grenzen. | Der Scope schließt nicht ausgewählte Protocol-/Strict-Verhalten aus. |
| Ownership und Cleanup | Resource-Owner, geliehene Daten, Error-Pfade und One-Time-Finish-/Destroy-Regeln sind dokumentiert. | Eine statische Regel ist keine Resilience-Evidence. |
| Definierte Intervention und Errors | Angeforderte Engine-Action und tatsächliche Host-Action-/Error-Abbildung sind unterscheidbar. | Eine Engine-Decision beweist keine client-sichtbare Action. |
| Englische und deutsche Dokumentation | Lesergerichtete Produktanleitung besitzt vollständige Begleitfassungen. | Strukturelle Parität allein beweist kein semantisches Verhalten. |
| Framework-Integration | Der Connector liefert einen Adapter-Seam und vom Framework konsumierbare Artefakte. | Ein Framework-Starter oder generierter Report ist keine Host-Promotion. |
| Test- und Evidence-Pfad | Build-/Konfigurations-/Smoke-/Lifecycle-/Evidence-Targets und Ergebnisgrenzen sind dokumentiert. | Eine Ebene promotet keine andere. |
| Kein nicht gestützter Readiness-Claim | Bekannte Evidence-Grenzen und `NOT EXECUTED`-Arbeit bleiben sichtbar. | Kein Connector wird durch Deklaration production ready. |

## Tatsächlicher Datenfluss und Lifecycle

Dies ist die gemeinsame tatsächliche Form, die durch Common Runtime,
Connector-Guides und den Selected-Run-Contract belegt ist. Ein Host kann Hook,
Filter, Service oder Middleware verwenden, darf aber die Ownership- und
Phasenregeln nicht umgehen.

```text
Client
  -> selected Host or Proxy
  -> Connector hook, filter, service, or middleware
  -> Host mapper
  -> Common Runtime and/or libmodsecurity
  -> requested decision and host intervention or forwarding
  -> logging and cleanup
  -> invocation-local raw evidence
  -> Framework normalization
  -> validation and reports
```

Die Common Runtime besitzt Engine, Rules, Konfigurationsstrings und interne
Transaction-Metadaten. Sie leiht einen gemappten Request/Response oder
Body-Chunk nur für den entsprechenden Aufruf. Der Host besitzt seine Objekte,
Buffer, Wire-Semantik und Commit-Semantik der Response.

| Schritt | Konsumierte Daten und Commit-Grenze | One-Time-Regel | Ergebnisgrenze |
| --- | --- | --- | --- |
| P1 | Connection-Metadaten, URI und Request-Header vor einer zulässigen Request-Action. | Connection/URI/Header genau einmal pro Transaction verarbeiten; keinen abgeschlossenen Request-Kontext wiederverwenden. | Eine Pre-Request-Decision kann nur vor dem Commit der relevanten Response durch den Host actionierbar sein. |
| P2 | Begrenzte Request-Body-Chunks; die Phase endet bei ausgewähltem Request-EOS. | Chunks dürfen sich wiederholen; `finish_request_body` erfolgt genau einmal, danach kein Append. | Ein ausgewähltes P2-Ergebnis beweist kein allgemeines Host-Streaming- oder Forwarding-Verhalten. |
| P3 | Response-Status und -Header vor oder an der Header-Commit-Grenze des Hosts. | Response-Header genau einmal vor P4 verarbeiten. | Eine angeforderte Action ist nur client-sichtbar, wenn der Host die Response noch ändern kann. |
| P4 | Begrenzte Response-Body-Chunks nach P3; die Phase endet bei ausgewähltem Response-EOS. Apache hängt jeden Daten-Bucket genau einmal an und reicht das normalisierte Präfix vor EOS sofort an den nächsten Filter weiter; nur das terminale EOS-Fragment wartet auf das P4-Finish. | Chunks dürfen sich wiederholen; <code>finish_response_body</code> oder unobserved completion erfolgt genau einmal, danach kein Append. Apache leitet das terminale EOS-Fragment nach diesem Finish genau einmal weiter oder verwirft es. | Action nach Commit ist hostspezifisch; Safe zeichnet ein konservatives tatsächliches Ergebnis auf statt eine committed Response umzuschreiben. Apache behandelt einen erfolgreichen Next-Filter-Pass als Commit, daher folgt ein EOS-only-Ergebnis nach einem Präfix der gemeinsamen Late-Action-Regel. |
| Logging und Cleanup | Finaler Transaction-State, begrenzte Metadaten, tatsächliche Host-Action und Artefakt-Provenance. | `finish` friert den Common-Flow ein; destroy ist an der Ownership-Grenze idempotent. | Logs/Events sind payload-sichere begrenzte Artefakte, keine allgemeine Runtime-Garantie. |

| Hostunterschied | Ausgewähltes dokumentiertes Verhalten | Status |
| --- | --- | --- |
| Apache | Request-/Output-Filter leihen APR-Buckets; P2 endet bei EOS; P4 hängt jeden Daten-Bucket genau einmal an, erhält Metadaten vor EOS und reicht dieses Präfix an den nächsten Filter weiter. Allein das terminale EOS-Fragment führt das eine P4-Finish aus. <code>r-&gt;sent_bodyct</code>/<code>eos_sent</code> sind für diesen Filter kein Commit-Nachweis. | <code>implemented</code>-Source-Contract und fokussierter Wiring-Test; aktuelle Native-Host-Evidence ist pending. |
| NGINX | Der Host liefert den Request-Body zunächst vollständig; der Connector iteriert ihn, daher ist P2 kein End-to-End-Request-Streaming. Response-Chains nutzen Filter-/EOS-Handling. | `verified` Source-Contract; kein Request-Streaming behaupten. |
| HAProxy | Native HTX leitet aktuelle Blocks weiter und finalisiert am HTTP-Ende. Das separate logische Profil <code>haproxy-spoe-spop</code> mappt P1/P2 über SPOP und P3/P4 über seinen verpflichtenden nativen HTX-Response-Companion. | `verified` Source-Contract; rohes SPOP allein ist keine Response-Phasen-Evidence. |
| Envoy | <code>ext_proc</code> mappt einen gestreamten gRPC-Austausch; Request-/Response-EOS oder Trailer schließen die relevante Phase. Das separate Profil <code>envoy-ext-authz</code> koppelt request-only ext_authz an seinen verpflichtenden Response-Observer. | `verified` Source-Contract; direktes ext_authz allein ist keine ext_proc- oder Response-Phasen-Evidence. |
| Traefik | Native Middleware und ihr lokaler UDS-Engine-Service halten eine Transaction pro Request; ResponseWriter-Commit begrenzt späte Action. Das separate Profil <code>traefik-forwardauth</code> koppelt request-only forwardAuth an seinen verpflichtenden Response-Observer. | `verified` Source-Contract; direktes forwardAuth allein ist keine Native-Middleware- oder Response-Phasen-Evidence. |
| lighttpd | Kanonisches <code>lighttpd-stock</code> ist ein traffic-owning Sidecar mit einem begrenzten HTTP/1.1-Austausch; <code>lighttpd-patched</code> ist ein separater nativer Pfad, dessen Hooks geliehene Identity-Entity-Ranges und ein EOS erhalten. | Stock-Sidecar-Source-/Component-Evidence ist keine Native-Stock-Modul-Host-Evidence; patched-native-Evidence ist getrennt; breite Fault Tolerance ist <code>out_of_scope</code>. |

Für die aktuellen Quellen liegt kein Selected-Core-Lauf vor. Der Lauf vom
2026-07-12 wurde als veraltet aus `reports/current/` entfernt; er bleibt in
der Git-Historie. Ein neuer Lauf muss
`make check-six-connector-core-completion` bestehen und seine Evidenz-Revision
festhalten, bevor ein Runtime-Label promotet wird. Der Selected Core bleibt auf
die genannten HTTP/1.1-Pfade und Cases begrenzt. Er behauptet keine
P4-Decisions pro Chunk, kein HTTP/2/HTTP/3, kein CRS, keinen vollständigen
Katalog, kein Strict-Post-Commit-Enforcement und keine Production Readiness.

## Ownership- und Cleanup-Invarianten

Ownership ist ein Produktvertrag. Ein Connector muss jede Resource auf
Success, terminaler Intervention, Parser-Fehler, Host-Cancellation und
Startup-Fehler freigeben, ohne einen Host-Pointer über seinen gültigen Callback
hinaus zu behalten.

| Resource | Owner | Borrower oder Consumer | Erforderliche Cleanup-Invariante |
| --- | --- | --- | --- |
| Host-Request-/Response-Objekt | Ausgewählter Host | Connector-Mapper und Common-Call-Grenze | Hostobjekt niemals in `common/` behalten; durch den Host-Lifecycle freigeben. |
| Apache-APR-Pools, Request-Kontext und Brigades | Apache/Request-Pool | Apache-Adapter während Hook-/Filter-Ausführung | Request-lokalen State im Request-Pool allokieren; am ersten EOS normalisieren, Daten/Metadaten vor EOS sofort an den nächsten Filter weiterreichen und nur das terminale EOS-Fragment nach dem einen P4-Finish freigeben oder verwerfen. Die Transaction beim Request-Cleanup freigeben. |
| NGINX-Request-Pool, Location-Konfiguration und Chains | NGINX | NGINX-Adapter und Common-Call-Grenze | Request-Kontext/Redirect-Kopie in `r->pool` halten; Chain-Buffer-Pointer nach Filter-Call nicht behalten; Transaction mit Request-Pool-Cleanup bereinigen. |
| HAProxy-HTX-Blocks und Filter-Kontext | HAProxy besitzt HTX; Filter besitzt eigenen Kontext/Snapshots | HTX-Adapter und Common-Call-Grenze | Nur aktuelle HTX-Daten leihen; Transaction und begrenzte Snapshots bei Detach, Reset, Reply und Error freigeben. |
| ModSecurity-/Common-Transaction | Common-Runtime-Transaction-Objekt und native Engine-Transaction | Connector ruft Phase-APIs auf | Erst nach erforderlichem EOS-State finishen, dann genau einmal destroyen; native Transaction auch auf Error-Pfad bereinigen. |
| Engine/Runtime, Rules und Runtime-Konfigurationsstrings | `common/` Runtime | Connector-Setup/-Shutdown | Einmal für den konfigurierten Owner-Scope erstellen; Event-Datei, Engine, Rules und kopierte Konfiguration beim Runtime-Destroy schließen. |
| Intervention und Redirect-URL | Host-Adapter besitzt Host-Materialisierung; Common-Decision trägt nur begrenzte Daten | Host-Action-Mapper | Redirect/Location vor Nutzung in die Host-Request-Lebensdauer kopieren; keine Caller-eigenen URL-Pointer behalten. |
| Request-/Response-Body-Buffer | Host | Common-Append-Call | Begrenzte Views/Kopien nur für den Call übergeben und Zähler/Trunkierung verfolgen. Ein Connector darf keinen Cross-Callback-Full-Response-Buffer halten. Apache hält nur sein terminales EOS-Fragment während dieses Filteraufrufs, keine vollständige Response über Callbacks hinweg. |
| Go-Request-State und CGo-Slices | Envoy-/Traefik-Service oder Middleware-Request-Scope | Common-/libmodsecurity-Bridge | Transiente Go-Slice-Daten bei Bedarf für einen CGo-Call kopieren; Stream-/Request-Map-State entfernen und Transaction bei EOF, Error oder normaler Completion finishen/destroyen. |
| UDS-Listener, Connection und Service-Session | Traefik-Native-Service-Prozess | Middleware und Protocol pro Request | Socket-Berechtigungen und Lokalität beschränken; Connection/Session und serverseitige Transaction bei normalem Finish, Client-EOF, Protocol-Error oder Startup-Fehler schließen. |
| Raw Evidence und Logs | Invocation-ausgewählter externer Evidence-/Log-Root | Parent-Producer und Framework-Consumer | Payload-frei, nach Connector/Profil/Run-ID begrenzt halten, Secrets redigieren und keine Runtime-Ausgabe committen. |

Die Common-API weist Body-Append nach Finalisierung, Response-Body-Arbeit vor
Response-Headers, doppelte Host-Action-Aufzeichnung und Transaction-Finish mit
unfertiger ausgewählter Streaming-/EOS-Phase zurück. Das sind `verified`
Source-Invarianten. Ein Connector muss sie auch dann erhalten, wenn sein
Host-Callback-Modell abweicht.

## Connector-Profil-Crosswalk

Direkte Route, separates Composite-Profil und ihre Evidence stehen absichtlich
in getrennten Spalten. Aus einem alternativen Profil oder einem stale
Capability-Manifest darf kein Selected-Route-Support abgeleitet werden.

| Connector | Direkter Produktpfad | Separater Composite- oder Compatibility-Pfad | Hostintegration und Engine-Grenze | Unterstützter Phasen-Scope und Grenze | Runtime-/Evidence-Status | Bekannte Grenze | Build-, Check-, Smoke- und Lifecycle-Targets |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Apache | `native-httpd-module` | Kein separater benannter Alternativpfad ist ausgewählt; die veraltete Legacy-MIME-Direktive ist kein Gate-Bypass-Pfad. | Natives httpd-Modul mit Common-/libmodsecurity-Mapping. | P1--P4; P4 leitet jedes begrenzte Präfix vor EOS weiter und schließt einmal bei EOS ab. | Source-/Wiring-Evidence ist aktuell; Native-Host-Runtime-Evidence ist pending. | Eine EOS-only-P4-Action nach einem weitergereichten Präfix ist spät: Safe zeichnet log-only auf und Strict verwendet den aufgezeichneten Abort-Pfad; keines wird zu client-sichtbarer Runtime-Evidence promoted. Die Existenz eines H1/H2-Runners ist keine Evidence. | `build-apache`, `check-config-apache`, `start-smoke-apache`, `runtime-smoke-apache`, `full-lifecycle-apache`, `evidence-check-apache` |
| NGINX | `native-nginx-http-module` | Kein separater benannter Alternativpfad ist ausgewählt; Apache-Syntax ist nicht kompatibel. | Natives NGINX-HTTP-Modul mit Common-/libmodsecurity-Mapping. | P1--P4; Host-vorbereiteter P2-Body und Filter-/EOS-P4. | Aktueller Report sagt `PASS`; hier `documented_not_runtime_verified`, ebenso Capability-Deklarationen. | Request-Body wird vom ausgewählten Adapter nicht End-to-End gestreamt; Strict-/Protocol-Claims bleiben getrennt. | `build-nginx`, `check-config-nginx`, `start-smoke-nginx`, `runtime-smoke-nginx`, `full-lifecycle-nginx`, `evidence-check-nginx` |
| HAProxy | `native-htx-filter` / `haproxy-htx` | <code>haproxy-spoe-spop</code> ist ein separates logisches Companion-Profil; roher <code>spoe-spop-agent</code> allein ist request-only. | Nativer HTX-Filter und Common-/libmodsecurity-Mapping; der Companion besitzt für sein logisches Profil die Response-Grenze. | Direktes P1--P4 auf HTX/EOS; Companion-P3/P4 benötigen eigene Evidence. | Aktueller Report sagt `PASS`; hier `documented_not_runtime_verified`; jede logische Profil-Capability bleibt getrennt begrenzt. | Safe P4 ist `log_only`; Strict-Post-Commit-Action ist im Selected Guide `not_attempted`. | `build-haproxy`, `check-config-haproxy`, `start-smoke-haproxy`, `runtime-smoke-haproxy`, `full-lifecycle-haproxy-htx`, `evidence-check-haproxy` |
| Envoy | `ext_proc` / `envoy-ext-proc` | <code>envoy-ext-authz</code> ist ein separates ext_authz-plus-Response-Observer-logisches Profil; direkter <code>http-ext-authz-service</code> ist request-only. | Gestreamter Envoy-External-Processor mappt gRPC-Messages auf Common/libmodsecurity; der Observer liefert die Companion-Response-Grenze. | Direktes P1--P4 über ausgewählte Stream-/EOS-Grenze; ext_authz-Response-Phasen benötigen Companion-Evidence. | Aktueller Report sagt `PASS`; hier `documented_not_runtime_verified`; jede logische Profil-Capability bleibt getrennt begrenzt. | Strict Reset/Cancellation wird nicht allein durch eine Service-Decision etabliert. | `build-envoy`, `check-config-envoy`, `start-smoke-envoy`, `runtime-smoke-envoy`, `full-lifecycle-envoy-ext-proc`, `evidence-check-envoy` |
| Traefik | `native-middleware` / `traefik-native-uds` | <code>traefik-forwardauth</code> ist ein separates forwardAuth-plus-Response-Observer-logisches Profil; direkter <code>http-forwardauth-service</code> ist request-only. | Native Go-Middleware kommuniziert mit einem privaten UDS-Common-/libmodsecurity-Engine-Service; der Observer liefert die Companion-Response-Grenze. | Direktes P1--P4 mit ResponseWriter-/EOS-Grenze; forwardAuth-Response-Phasen benötigen Companion-Evidence. | Aktueller Report sagt `PASS`; hier `documented_not_runtime_verified`; jede logische Profil-Capability bleibt getrennt begrenzt. | Safe P4 ist `log_only`; nativer Strict-Abort bleibt getrennte Evidence-Arbeit. | `build-traefik`, `check-config-traefik`, `start-smoke-traefik`, `runtime-smoke-traefik`, `full-lifecycle-traefik-native`, `evidence-check-traefik` |
| lighttpd | Kanonisches Stock <code>lighttpd-stock</code> / <code>stock-lighttpd-sidecar</code>; separates <code>lighttpd-patched</code> / <code>patched-native-lighttpd</code>. | Natives <code>stock-lighttpd</code> und die Legacy-Bridge sind <code>compatibility_only</code>; keines der logischen Profile ist Fallback des anderen. | Das Stock-Sidecar besitzt einen begrenzten HTTP/1.1-Austausch; das versionsgebundene gepatchte Modul mappt ausgewählte geliehene Entity-Ranges auf Common/libmodsecurity. | Stock-Sidecar besitzt P1--P4 in seiner Component-Grenze; gepatchtes natives P1--P4 benötigt separat ausgewählte HTTP/1-Identity-Range-Evidence. | Das aktuelle Hostfamilien-Target ist <code>full-lifecycle-lighttpd-patched</code>; es ist keine Stock-Sidecar- oder Native-Stock-Host-Evidence. | Compression, HTTP/2, nicht ausgewähltes Buffering und Strict-Client-Abort sind <code>out_of_scope</code>. | `build-lighttpd`, `check-config-lighttpd`, `start-smoke-lighttpd`, `runtime-smoke-lighttpd`, `full-lifecycle-lighttpd-patched`, `evidence-check-lighttpd` |

Das Root-Makefile behält Aliase wie `full-lifecycle-haproxy`,
`full-lifecycle-envoy`, `full-lifecycle-traefik` und
`full-lifecycle-lighttpd` für ihre ausgewählten Targets. Für Evidence und
Dokumentation ist die explizite Target-Identität zu verwenden, damit eine
Compatibility-Ausführung nicht als Full Lifecycle fehlklassifiziert wird.

## Konfigurationsvertrag und sicherheitsrelevante Defaults

Konfiguration hat getrennte Host-/Connector-, Common-Runtime- und
ModSecurity-Engine-Layer. Ein Wert auf einem Layer konfiguriert keinen anderen
implizit.

| Konfigurationsort oder Input | Owner | Zweck | Status und Grenze |
| --- | --- | --- | --- |
| `modsecurity-connectors/<name>`, seine Vorlage `connectors/<name>/` und versionierte Profildateien | Parent-Connector | Hostsyntax, hostspezifische Service-/Middleware-/Filter-Konfiguration, Installations-/Build-Inputs und ausgewählte Profile. | Als versionierte Konfiguration `verified`; ein Load beweist keinen Traffic. |
| Konfigurations-Parser von `modsecurity-core`, mit `common/runtime/msconnector_runtime*.c` als Referenz für noch nicht portierte Runtime-Keys | Parent-Kern | Neutrale `key=value`-Runtime-Konfiguration, Limits, Event-Pfad und Engine-Rule-Source. | `verified` Parser-/Source-Contract; ein Key ist keine Host-Directive. |
| Framework `connector_suite/common/rules/` und produktive Regel-/Konfigurationseingaben | Framework-Testfixtures / produktive Parent-Konfiguration | Targeted Fixture-Regeln gehören dem Framework; produktive Regeln sind explizite Produkteingaben. | Bis zur Nutzung durch passende abgegrenzte Evidence `documented_not_runtime_verified`. |
| `modules/ModSecurity-test-Framework/tests/` und Framework-Variablen | Framework | Wiederverwendbare Cases, Rules, Schemas, Katalogauswahl, Runner-Defaults und Normalisierung. | Framework-eigene Testinputs; der Parent zeichnet die hostspezifische effektive Konfiguration auf. |
| `BUILD_ROOT`, `EVIDENCE_ROOT`, `VERIFIED_RUN_ROOT`, Ports, Binary-Pfade und UDS-Pfade | Invocation-/CI-Operator | Externer Build-/Cache-/Runtime-/Log-/Evidence-Ort und Host-Launch-Werte. | Lokale/Runtim-Werte; niemals versionierte Secrets oder Capability-Nachweis. |
| Secrets, Credentials, Cookies, Tokens und private Schlüssel | Externer Secret-Mechanismus | Runtime-Authentisierung oder privater Deployment-Input, wenn nötig. | Für versionierte Beispiele, Reports und dieses Konzept `out_of_scope`. |

| Kontrolle | Quellenbasierter Default oder ausgewählter Wert | Security-Wirkung und Klassifikation |
| --- | --- | --- |
| `enabled` | Common-Runtime-Default `off`. | Bezogen auf Common-Enforcement fail-open, bis er explizit aktiviert wird; keine repositoryweite Host-Failure-Policy. |
| Header-Limits und `max_event_json_bytes` | Common-Runtime-Defaults begrenzen Header-/Eventmetadaten. | Body-Arbeitspuffer sind inkrementell und wählen kein Gesamtinspektionslimit. |
| `SecResponseBodyLimit` / `SecResponseBodyLimitAction` | Nur Engine-Regelkonfiguration; keine Connector-Option oder -Defaults. | libModSecurity entscheidet allein über Response-Inspection-Limit, Reject und ProcessPartial. |
| `SecRequestBodyLimit` / `SecRequestBodyLimitAction` / `SecRequestBodyNoFilesLimit` | Nur Engine-Regelkonfiguration; keine Connector-Option und kein Default. | Native libModSecurity wählt die Request-Inspektion und bewahrt tatsächliche DetectionOnly-Semantik; begrenzte Autorisierungshostprofile bleiben separat dokumentierte Einschränkungen. |
| `default_block_status` und `default_error_status` | Common-Runtime-Defaults `403` und `500`. | Für eine disruptive native Intervention ohne Redirect-URL bleibt ein erlaubter Engine-Blockstatus erhalten; jeder andere Status wird auf einen erlaubten `default_block_status`, andernfalls `403`, gemappt. Eine nichtleere Redirect-URL behält einen 3xx-Status bei oder mappt jeden anderen Status auf `302`. Diese Kanonisierung ersetzt nicht die getrennte Common-Policy `invalid_engine_response` und beweist keine einheitliche fail-closed Response. |
| `response_body_mode` und `phase4_mode` | Common-Runtime-Defaults `none` und `off`. | Standardmäßig wird kein P4-Input verarbeitet. `off` erhält native Interventions-/Fehlerbehandlung; explizit ausgewähltes `safe` oder `strict` steuert die unterstützte späte Aktion und keine Body-Größenlimits. Native Engine-Reject-Ergebnisse und echte Fehler bleiben Fehler. |
| Envoy `failure_mode_allow` | Ausgewählte `ext_proc`-Templates setzen `failure_mode_allow: false`. | Ausgewählte Konfiguration dokumentiert fail-closed Processor-Erreichbarkeit; keine Evidence für jedes Envoy-Deployment. |
| `rules_remote_key` / `rules_remote_url` und externe Downloads | Policy A: registrierte Konfigurationseingaben sind technisch deaktiviert. | Jede nicht leere Remote-Rule-Konfiguration wird vor Loader, Download, Origin-Fallback oder Secret-Weiterleitung abgelehnt; eine zukünftige Policy bräuchte separate Prüfung und Evidence. |

Die gemeinsamen Source-Standards stehen in `modsecurity-core` (Modul
`options`), portiert aus dem früheren `common/include/msconnector/options.h`. Ein explizit ausgewähltes Safe- oder
Strict-Beispiel ändert den Source-Standard nicht.

Die dokumentierten Selected-Core-Reports beschreiben Safe P4 als angefordertes
`deny`, tatsächliches `log_only`, sichtbares HTTP 200 und keinen
Connection-Abort nach einer committed Response. Das ist eine abgegrenzte
Late-Intervention-Beobachtung, kein globaler Availability- oder Security-
Default, und darf nicht zur Charakterisierung eines nicht ausgeführten
Apache-Native-Host-P4-Ergebnisses verwendet werden.

## Test-, Evidence- und Report-Modell

| Ebene | Was sie belegen kann | Was sie nicht belegen kann |
| --- | --- | --- |
| Syntax-Check | Die geprüfte Datei parst unter dem benannten Tool. | Produktverhalten, Host-Traffic oder Security. |
| Contract-Test | Den expliziten Source-, Schema-, Path-, Privacy- oder Wiring-Contract. | Eine echte Host-Ausführung. |
| Unit-Test | Ein fokussiertes Funktions- oder Komponentenverhalten mit testgesteuerten Inputs. | Einen Host-Lifecycle oder ein Production-Ergebnis. |
| Build | Der ausgewählte Source-/Build-Schritt schließt ab. | Konfigurationsladen oder Traffic-Verhalten. |
| Konfigurationscheck | Ausgewählte Konfiguration parst oder lädt. | Request-/Response-Verhalten oder Rule-Coverage. |
| Smoke-Test | Die enge Host-/Service-Übung, die sein Target benennt. | Full Lifecycle, Katalogvollständigkeit oder Promotion. |
| Runtime-Test | Seine ausdrücklich aufgezeichnete Hostbeobachtung. | Andere Profile, Protocols oder nicht aufgezeichnete Capabilities. |
| Full-Lifecycle-Test | Das ausgewählte Profil und erforderliche Artefaktproduktion. | Production Readiness, vollständige Matrix, CRS oder alle Protocols. |
| Kanonische Evidence | Ein run-scoped Ergebnis, gebunden an Connector, ausgewähltes Profil, Rules, Konfiguration, Run-ID und erforderliche Artefakte. | Einen neuen Run oder breiteren Produkt-Claim. |
| Generierter Report | Die Darstellung seiner deklarierten Inputs durch einen Generator. | Aktuelle Wahrheit, wenn seine Inputs stale oder fehlend sind. |
| Production-Release-Entscheidung | Eine getrennte reviewte Betriebsentscheidung. | Automatische Folge einer vorigen Ebene. |

Alle früheren Parent-Testklassen gehören jetzt zum Framework, einschließlich
Repository-Governance, Produktverträgen, connectorspezifischen Seams und
Provisionierungsprüfungen. Die frühere Platzierungsbewertung und Empfehlungen
zum Verbleib im Parent sind ersetzt. Bis das Framework die Rust-Crates testet,
sind deren eigene Rust-Tests (`make test-rust`) der Testnachweis des Parent. Historische Tests und Berichte behalten ihren ursprünglichen
Evidenzumfang; ihre Verschiebung erzeugt keinen neuen Runtime-Nachweis.

Aktuelle generierte Reports müssen nach Freshness interpretiert
werden. Die generierte `report-freshness.generated.md` benennt den älteren Run
`2026-06-16T19-12-00Z-614c8049` und markiert viele Reports als `stale`,
`skipped` oder `skipped_stale_input`. Daher sind diese Snapshots für aktuelle
Promotion `unknown`. Sie überschreiben und verifizieren auch nicht unabhängig
den abgegrenzten aktuellen Core-Report; erst nach gültigen Inputs über ihre
Generatoren refreshen, niemals hand editieren.

## Security-Modell

| Grenze | Erforderliche Regel |
| --- | --- |
| Untrusted HTTP-Daten | Request-/Response-Method, URI, Header, Body-Ranges, Status und Protocol-Metadaten als untrusted behandeln; begrenzte neutrale Mappings vor Common-/Runtime-Nutzung validieren. |
| Limits und Buffering | Dokumentierte Header-/Body-/Event-Limits durchsetzen und keinen connector-eigenen vollständigen Response-Buffer über Callbacks hinweg halten. Ein terminales EOS-Fragment darf nur für seinen einen begrenzten Finalisierungsaufruf gehalten werden. |
| Paths und Symlinks | Sichere externe Roots verwenden; Artefakt-/Config-Pfade validieren und Runtime-/Generated-Ausgabe nicht aus dem ausgewählten Root entweichen lassen. |
| Downloads und Provenance | Explizite Workflows, deklarierte Source/Pins/Checksummen soweit bereitgestellt und keinen stillen System-Binary- oder Network-Fallback verwenden. |
| Intervention-Ownership | Angeforderte Engine-Decision von bestätigter Host-Action trennen; Redirect-Daten in den Host-Owner kopieren; nach Commit kein client-sichtbares Ergebnis erfinden. |
| UDS und Services | Traefik-artige lokale Sockets privat, berechtigungsbeschränkt, begrenzt und auf allen Connection-Outcomes bereinigt halten. |
| TLS-Redirects und Header | Host-Validierung anwenden, bevor Redirect-/Location-Output gesetzt wird; Redirect-Tokens oder untrusted Header-Werte nicht ohne Sanitization loggen. |
| Logging und Redaction | Events/Results payload-frei und begrenzt halten; Bodies, Cookies, Authorization, Credentials, private Schlüssel und geheime Konfiguration auslassen. |
| CI und Workflows | Actions pinnen und Repository-Paths/-Contracts validieren; CI-Erfolg ist kein Host-Runtime-Security-Claim. |
| Failure-Policy | Eine hostspezifische fail-open-/fail-closed-Entscheidung dokumentieren; keine aus Common-Defaults oder Safe-P4-Verhalten ableiten. |

Dieses Konzept promotet kein bestätigtes Security-Finding. Unbestätigte
Scanner-Kandidaten oder historische Notizen bleiben unbestätigt, bis eine
Source-to-Sink-Analyse und der passende Evidence-Record sie validieren.

## Erweiterungsregeln für Feature oder neuen Connector

Für einen neuen Connector oder ein wesentliches connectorübergreifendes Feature
ist diese Reihenfolge einzuhalten:

1. Das Host-Integrationsmodell beschreiben und die Architekturgrenze festlegen.
2. Ausgewählte Lifecycle-Phasen, Commit-Grenze und explizite Ausschlüsse deklarieren.
3. `modsecurity-core`-Contracts für neutralen Lifecycle, Limits, Decisions, Logging und Errors wiederverwenden.
4. Hostspezifische Mapper, Hooks/Filter/Services/Middleware, Actions und die `Ops`-Implementierung über `modsecurity-rs` im Crate des Hosts unter `modsecurity-connectors/` implementieren.
5. Ownership, geliehene Daten, Intervention-/Redirect-Lebensdauer und Cleanup auf Success- und Error-Pfaden dokumentieren.
6. Reproduzierbaren Build, Packaging/Installation und versionierte Konfiguration bereitstellen.
7. Produktvertragstests und hostspezifische Testadapter im Framework ergänzen; produktives Hostverhalten bleibt im Parent.
8. Framework-Adapter erstellen oder anpassen; Framework-Cases, Schemas, Runner und Normalizer wiederverwenden.
9. Trust Boundaries, Limits, Redaction, Downloads, UDS-/Transport-Berechtigungen und Failure-Policy analysieren.
10. Vollständige englische und deutsche Produkt-, Connector-, Konfigurations-, Lifecycle- und Limitation-Dokumentation ergänzen.
11. Erforderliche Source-/Contract-/Konfigurationschecks ausführen und bei einem Runtime-Claim abgegrenzte Runtime-Evidence erzeugen.
12. Reports über ihren Generator erzeugen und frische kanonische Artefakte von stale Snapshots unterscheiden.
13. Change Record und jeden betroffenen ADR aktualisieren und beide mit finalem Diff und tatsächlichen Checks abgleichen.

## Aktuelle Abweichungen vom Zielkonzept

| Bereich | Gewünschter Zustand | Aktueller beobachteter Zustand | Abweichung | Empfohlene Folgeaufgabe | Priorität | Repository |
| --- | --- | --- | --- | --- | --- | --- |
| Rust-Migration | Jeder Host-Connector ist ein Rust-Crate über `modsecurity-core` und `modsecurity-rs`. | `modsecurity-core` portiert die Common-Schicht bis auf Runtime-Kern, MRC1-Transport, HTTP-Authorization-Service und Teile von MRC1-Client und JSONL-Event-Writer. Das Envoy-ext_proc-Crate ist ein Protokollgerüst; die übrigen Hosts haben Gerüste. Die C/Go-Connectoren in `connectors/` bauen nicht mehr. | Kein funktionsfähiger Host-Connector. | Runtime-Port abschließen, dann die Connectoren Host für Host neu schreiben; jede Vorlage entfernen, sobald ihr Crate fertig ist. | High | Parent |
| Verbindliches Zielkonzept | Eine explizite Produkt-Monorepo-Zielquelle. | Die aktuelle Architektur ist current-state-orientiert; ein Zielkonzept gab es nicht. | Durch dieses Dokument adressiert, vorbehaltlich Review/Annahme. | Dieses Konzept aktuell halten und künftige ADRs verlinken. | High | Parent |
| ADR-Prozess | Kleiner versionierter ADR-Prozess für dauerhafte connectorübergreifende Entscheidungen. | Es wurde kein ADR-Verzeichnis/-Prozess gefunden. | Durch `docs/decisions/README.md` adressiert; keine rückwirkenden ADRs werden angelegt. | `ADR-001` bis `ADR-005` nur annehmen, wenn jede Entscheidung bereit ist. | Medium | Parent |
| Capability-Integrationsmodi | Ausgewähltes Profil und Capability-Metadaten stimmen überein. | HAProxy-, Envoy-, Traefik- und lighttpd-Manifeste benennen Legacy-/Alternativmodi, während aktuelle Route-Dokumentation ausgewählte native Routen benennt. | `documented_not_runtime_verified` Metadaten-Divergenz. | Metadaten/Manifeste und Generatoren in einer getrennten reviewten Änderung angleichen. | High | Parent |
| Runtime-Report-Provenance | Ein aktueller profilpassender kanonischer Artefaktsatz stützt jedes Runtime-Label. | Aktuelle Reports halten keinen Selected-Core-Lauf fest; die veralteten Ergebnisse vom 2026-07-12 wurden entfernt. | Der Runtime-Status ist `unknown`. | Den Selected Core ausführen und seine Evidenz-Revision festhalten, bevor ein Runtime-Status promotet wird. | High | Parent + Framework |
| Generated-Report-Freshness | Aktuelle Reports leiten sich aus frischen Inputs für geprüfte Revisionen ab. | Viele generierte Reports zitieren den älteren Input `2026-06-16T19-12-00Z-614c8049` und sind `stale` oder skipped. | Sie sind für aktuelle Promotion `unknown`. | Mit gültigen Inputs über den Generator reproduzieren/refreshen; nicht hand editieren. | High | Parent + Framework |
| Common-Design-Notiz | Aktuelle Designnotizen beschreiben ausgewählte Produktpfade. | `common/docs/design.md` und `common/docs/design.de.md` beschreiben jetzt die aktuelle Common-Grenze und unterscheiden Kompatibilitätsmaterial von ausgewählten Routen. | Durch `CR-20260714-common-design-note` und den Common-Designnotiz-Contract in `check-bilingual-docs` adressiert. | Die Notiz bei Änderungen ausgewählter Routen mit verbindlichem Konzept, Architektur und Connector-Guides synchron halten. | Medium | Parent |
| Testgrenze | Sämtliche Tests und Testinfrastruktur gehören ins Framework; Parent behält Produkt und gepinnte Einstiege. | Im Migrationsworktree implementiert; finale Integration und Hostvalidierung bleiben erforderlich. | Die Rust-Crates werden noch nicht vom Framework getestet. | Revisionsgebundene Validierung und getrennte PR-Delivery abschließen. | High | Parent + Framework |
| Generator-/Output-Ownership | Framework besitzt Testreport-Generatoren; Ausgaben sind deklarierte externe Laufartefakte oder generatorverwaltete versionierte Snapshots. | Vorhandene historische Parent-Berichte bleiben historisch. | Runtime-Freshness bleibt bis zur Input-Revalidierung ungeprüft. | Über den deklarierten Framework-Generator regenerieren; generierte Evidence nie handeditieren. | Medium | Parent + Framework |
| Connector-Selbstständigkeit | Jeder Connector kann mit `common/` ein dokumentiert baubares/installierbares Produkt bilden. | Root-Targets und Connector-Material existieren, aber Packaging-/Installationsvollständigkeit ist nicht einheitlich durch einen aktuellen Evidence-Record belegt. | `documented_not_runtime_verified`. | Build-/Packaging-/Installationsvertrag jedes Connectors auditieren und abgegrenzte Ergebnisse aufzeichnen. | Medium | Parent |
| Einheitliche beobachtbare Contracts | Geteilte Phasen-, Limit-, Intervention-, Logging-, Cleanup-, Konfigurations- und Evidence-Bedeutung über Hosts hinweg. | Hostimplementierungen unterscheiden sich zwangsläufig; Selected Core ist abgegrenzt und Strict-/Protocol-Coverage unvollständig. | Unterschiede sind nur explizit zulässig; breitere Gleichwertigkeit ist `out_of_scope`. | Targeted Evidence-/ADR-Arbeit für Strict-Verhalten und Protocol-Scopes ergänzen. | Medium | Parent + Framework |

## Definitionen und bekannte Grenzen

| Begriff | Verbindliche Definition |
| --- | --- |
| supported | Eine Fähigkeit ist nur für den genannten Connector, das ausgewählte Profil, den dokumentierten Scope und die erforderliche Evidence-Stufe supported; niemals allein aus Source-Präsenz abgeleitet. |
| selected profile | Die explizite Profil-/Target-Identität des Root-Lifecycle-Contracts für einen Connector, etwa `ext_proc` oder `native-htx-filter`. |
| compatibility path | Ein getrennt beibehaltener alternativer, Legacy-, Beispiel- oder Migrationspfad, der ein ausgewähltes Profil nicht ersetzt. |
| experimental | Ein ausdrücklich als nicht stabil gelabelter Scope mit eigener Evidence und Limitationen; dieses Dokument labelt keinen Selected-Core-Pfad stillschweigend als experimental. |
| runtime verified | Ein run-scoped Claim, gestützt durch erforderliche kanonische Host-Artefakte, ausgewähltes Profil, effektive Konfiguration, Rule-Input und Result-/Event-Validierung. |
| not executed | Ein bewusst nicht ausgeführter Status; weder PASS noch FAIL oder unsupported. |
| blocked | Eine deklarierte Voraussetzung fehlt, ist unsicher oder absichtlich nicht verfügbar; kein negatives Capability-Ergebnis. |
| unknown | Die Repository-Evidence belegt Fakt, Verhalten, Freshness oder Promotion-Status nicht. |
| production ready | Eine getrennte Release-/Betriebsentscheidung mit eigener Evidence und Risk Acceptance; kein Selected-Core-PASS bedeutet dies automatisch. |
| generated evidence | Ausgabe eines deklarierten Generators aus identifizierten Inputs; gültig nur innerhalb ihres Freshness-/Provenance-Contracts und niemals hand editiert. |
| manually maintained documentation | Versionierte lesergerichtete Prosa oder Change Record, bei Bedarf bilingual gepflegt, und kein Ersatz für rohe oder generierte Runtime-Artefakte. |

Bekannte Grenzen sind auf Repository-Evidence beschränkt: Die ausgewählte
Evidence ist ein HTTP/1.1-Compact-Core; erweiterte Kataloge sind
`NOT EXECUTED`; Generated-Report-Freshness ist uneinheitlich; Strict-
Post-Commit-Enforcement, CRS, vollständiges HTTP/2/3, Compression/nicht
ausgewählte Buffer, vollständige Matrixabdeckung, Long-Running-Resilience und
Production Readiness sind `out_of_scope`, soweit keine getrennte Evidence etwas
anderes sagt. Capability-/Compatibility-Deklarationen dürfen diese Grenzen
nicht umgehen.

## Entscheidungsprozess und verwandte Referenzen

Für dauerhafte Entscheidungen die bilinguale [ADR-Anleitung](decisions/README.de.md)
verwenden; die empfohlenen ersten Entscheidungen betreffen Parent-/Framework-
Grenze, host-neutralen Kern (`modsecurity-core`), geteilte P1--P4-Semantik,
Connector-Selbstständigkeit und Parent-gegenüber-Framework-Tests. Keinen großen
historischen ADR-Satz ohne fokussierte Entscheidungsaufgabe nachtragen.

Dieses Dokument vor einer wesentlichen Architektur-, Lifecycle-, Connector-,
Testgrenzen- oder Security-Änderung lesen. Danach die aktuelle
[Architektur](architecture.de.md),
[Tests und Evidence](testing-and-evidence.de.md), den
[gemeinsamen Transaktions- und Phasenvertrag](../common/docs/transaction-phase-contract.de.md),
die passende Connector-Vorlage und den zugehörigen Change Record lesen. Der
lokale Codex-Kontext ist nur Arbeitsunterstützung; dieses versionierte Konzept
ist die Zielzustandsquelle des Produkts.
