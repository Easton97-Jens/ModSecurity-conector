# Traefik-Connector

**Sprache:** [English](traefik.md) | Deutsch

## Hier beginnen

Traefik besitzt zwei logische Profile. `traefik-native-uds` ist die direkte
native Middleware-Route mit lokalem privatem Engine-Service.
`traefik-forwardauth` verwendet forwardAuth für Request-Phasen und benötigt
für P3/P4 seinen privaten Response-Observer.

Beginnen Sie mit den [Traefik-Beispielen](../../examples/traefik/README.de.md),
normalerweise dem `safe`-Native-UDS-Bundle. UDS-Verzeichnisse und
Service-Endpunkte bleiben privat; forwardAuth allein ist keine vollständige
responsefähige Route.

## Überblick

Traefik verwendet den ausgewählten <code>native-traefik-middleware</code>-Pfad:
einen Local-Plugin-/Middleware-Pfad mit einem privaten UDS-
Common/libmodsecurity-Engine-Service. Der beibehaltene forwardAuth-Service ist
ein getrennter Kompatibilitätspfad. Dieser Guide beschreibt die ausgewählte
HTTP/1.1-P1--P4-Safe-Grenze und behauptet keine Produktionsreife, keine
CRS-Vollständigkeit, keine vollständige Protokollabdeckung, keinen Strict-Late-
Abort, kein First-Byte-Verhalten, kein No-Full-Response-Buffering und keine
vollständige Matrix.

## Architektur und Ownership

Die native Middleware besitzt Traefik-artige Request-/Response-Behandlung,
ResponseWriter-Verhalten, Plugin-Lifecycle und UDS-Client-Interaktion. Der
lokale Engine-Service besitzt begrenztes Protokoll-Framing pro Transaktion und
explizites Finish-/Destroy-Handling. Common besitzt neutrale Runtime-
Konfiguration, Engine-Aufrufe, Limits, Entscheidungen und payload-sichere
Events; es besitzt weder Traefik-Objekte noch Commit-Semantik.

| Lifecycle-Bereich | Ausgewählte native Verantwortung | Grenze |
| --- | --- | --- |
| P1/P2 | Ausgewählten Requestpfad auf eine private Engine-Session mappen | Body-Modus und Hostverhalten bleiben profilspezifisch |
| P3 | Response-Header vor/an der Host-Writer-Grenze verarbeiten | Tatsächlicher Writer-Commit bestimmt Interventionsmöglichkeiten |
| P4 | Begrenzte Response-Ranges mit konservativem Post-Commit-Ergebnis verarbeiten | Ausgewähltes Safe-Ergebnis ist <code>log_only</code> |
| Service-Cleanup | Genau eine Transaktion pro ausgewähltem Request finish/destroy | Fokussierte Sourcetests sind kein Hostverkehrsclaim |

### Request-Body vor dem Phase-2-Urteil

Gemäß der [Request-Body-Hold-Richtlinie](request-body-hold-policy.de.md)
wählen die Blocking-Bündel den experimentellen
[Pre-Upstream-Phase-2-Hold](../../connectors/traefik/native_middleware/README.de.md)
als Default: Die Middleware spoolt die inspizierten Bytes
(<code>requestHoldDirectory</code>) und spielt sie erst nach einem
P2-Allow zurück, ein P2-Deny lässt das Backend also mit null Body-Bytes
zurück. Protokoll-Upgrades und CONNECT werden nicht unterstützt. Ohne
die Hold-Einstellung — die <code>off</code>- und DetectionOnly-Betriebsformen —
wird jeder inspizierte Chunk an den Reverse-Proxy weitergeleitet, bevor das
P2-Urteil fällt, das beim Erreichen von EOF trifft; mit Chunked-Bodies, oder
mit einem vom letzten Chunk getrennten EOF, kann der Upstream also den
vollständigen Body zuerst erhalten.

Nichtterminale Informationsantworten (100--199 außer 101) werden weitergeleitet,
ohne Request-EOS/P2, finales P3 oder den finalen Headers-sent-/Commit-Zustand zu
verbrauchen. P3 prüft vor dem Commit genau einmal den tatsächlichen Status und
die Header der finalen Antwort, einschließlich erst nach einer Informationsantwort
hinzugefügter Header. Die Header-Limits gelten weiterhin für Informationsantworten.
Ein finales P3-Deny oder Redirect unterdrückt den Upstream-Body; die Middleware
kann ihren eigenen Ablehnungsbody senden. Dafür ist kein vollständiges
Response-Buffering erforderlich. 101 Switching Protocols behält das bestehende
Final-Header-/Upgrade-Verhalten; ein erfolgreiches Hijack übergibt die Verbindung
und erzeugt kein künstliches HTTP-Response-EOS.

## Build

Der [Traefik-Compiler-Guide](../build/compilers/traefik.de.md) beschreibt
ausgewählte Build-/Service-/Runtime-Komponentenverfahren. Der code-nahe
[Traefik-Source-Guide](../../connectors/traefik/README.de.md) und
<code>connectors/traefik/native_middleware/</code> dokumentieren das lokale
Source-Layout. Unit-/Build-/Self-Test-Stufen bleiben von einem echten Hostlauf
getrennt.

## Konfiguration

Die vollständige statische/dynamische/native-Plugin-/Common-Runtime-
Konfigurationsoberfläche, Defaults, Platzhalter und forwardAuth-
Kompatibilitätsfelder stehen in der
[Traefik-Konfigurationsreferenz](../../examples/traefik/configuration-reference.de.md).
Der ausgewählte native UDS-Pfad und forwardAuth haben verschiedene Response-
Sichtbarkeit; ein forwardAuth-Request-Ergebnis darf nicht als nativer P3-/P4-
Nachweis befördert werden.

### Request-Header bei forwardAuth

**ModSecurity prüft nur die Header, die Traefik an diesen Dienst weiterreicht.**
Die mitgelieferten forwardAuth-Beispiele setzen `authRequestHeaders` nicht, deshalb
reicht Traefik alle weiter. Wer diese Liste setzt, muss wissen: Regeln für Header,
die darin fehlen, zum Beispiel `User-Agent` oder `Cookie`, greifen dann nie, und es
erscheint keine Fehlermeldung. Das betrifft auch viele CRS-Regeln. Weitergereichte
Cookies und Anmeldedaten erreichen den Autorisierungsdienst, deshalb muss er auf
Loopback bleiben. Die native UDS-Route sieht alle Request-Header.

`forwardAuth` ist eine eingeschränkte Variante. Sie unterstützt kein Strict, prüft
Request-Bodys nur bis `maxBodySize` und braucht für die Phasen 3 und 4 das
Observer-Plugin. Das Plugin prüft unter Linux die Identität des Companion-Prozesses
und braucht deshalb `useUnsafe: true` in der statischen Konfiguration. Soll sich
Traefik wie die anderen Connectoren verhalten, die native UDS-Route verwenden.

## forwardAuth als logischer Response-Companion

Das <code>forwardAuth</code>-Request-Protokoll kann P3/P4 nicht selbst
transportieren. Sein Authorization-Service übergibt dieselbe lebende
Common-/native Transaktion nach abgeschlossenem P1/P2 an einen begrenzten,
TTL-befristeten Response-Companion (standardmäßig 64 ausstehende Übergaben,
128 Einträge und 30 s; siehe die Schlüssel <code>response_companion_*</code>
in der [Common-Connector-Konfiguration](../../examples/common/common-connector-configuration.de.md)).
Er gibt genau einen
serverseitig erzeugten opaken 256-Bit-Response-Handle aus, niemals eine
Transaktions-ID, Connector-ID oder Host-ID. Der private MRC1-Listener
akzeptiert diesen Handle genau einmal; damit bleibt jeder zurückgehaltene
native State in der Common Runtime.

Das mitgelieferte Response-Observer-Plugin sowie die Artefakte
<code>traefik-response-observer-{static,dynamic}.yaml</code> machen forwardAuth
und seinen Response-Observer zu einer logischen Connectorlösung. Die dynamische
Kette lautet <code>forwardAuth -&gt; response observer -&gt; upstream</code> und
erlaubt aus der Authorization-Antwort ausschließlich
<code>X-Msconnector-Response-Handle</code>. Der Observer claimed und entfernt
diesen Header vor dem Upstream-Handler. Er sendet P3 vor dem Writer-Commit,
P4-Chunks/EOS danach, zeichnet die tatsächliche Hostaktion auf und gibt
deterministisch frei oder cancelt. Er verwendet ausschließlich private UDS;
der Standard-Companion-Pfad liegt unter <code>/run/modsecurity</code>, dessen
kanonisches owner-only Parent mit <code>0700</code> der Operator bereitstellen
muss. Es gibt keinen TCP-Fallback.

Fehlende, fehlerhafte, abgelaufene, doppelte, wiederverwendete oder nicht
erreichbare Handles werden vor dem Upstream-Response-Commit fail-closed
behandelt. Ein fehlerhaftes MRC1-Ergebnis, ein Deadline-Ablauf oder ein
Cleanup-Fehler folgt demselben Fehler-/Cancel-Pfad; TTL-Ablauf zeichnet Timeout
auf und zerstört zurückgehaltenen State. Disruptive Engine-Ergebnisse nach dem
Commit werden als Log-only aufgezeichnet, weil Traefik die Response nicht
rückwirkend umschreiben kann. Das lokale Plugin bietet weder
<code>Unwrap</code> noch <code>Hijacker</code> und umgeht diese Grenze damit
nicht.

Diese Dateien und ihre Component-Tests sind Source-Level-Evidence. Eine
eingesetzte Traefik-Instanz benötigt weiterhin Plugin-Load-, Konfigurations-
und Traffic-Evidence, bevor sie als Host-Runtime-Evidence beschrieben wird.

Der [gemeinsame Transaktions- und Phasenvertrag](../../common/docs/transaction-phase-contract.de.md)
definiert Zustandsmaschine und einheitliche Entscheidungsrichtlinie.

## P1--P4-Lifecycle und lokaler Engine-Service

Der ausgewählte native Hostcheck staged die Middleware in einem isolierten
Local-Plugin-Workspace, startet den privaten Engine-Service und zeichnet
ausgewählte P1-/P2-/P3- und Safe-P4-Metadaten auf. Das Service-Protokoll ist
begrenzt und pro Transaktion; sein lokaler Self-Test begründet kein globales
Hostverhalten.

| Frage | Erforderlicher Nachweis |
| --- | --- |
| Nativer Hostpfad | Plugin-Load-Bestätigung, ausgewählter Verkehr und passende Integrationsmetadaten |
| P3 | Response-Header-Timing-/Commit-Metadaten und tatsächliches sichtbares Ergebnis |
| Safe P4 | Ursprüngliche sichtbare Response, <code>log_only</code> und Post-Commit-Metadaten |
| Strict P4 | Ein getrennt bewiesener Host-/Client-Abort, kein konfigurierter Service-Modus |

## Tests und Nachweise

Führen Sie nur die für die Frage benötigte Target-Ebene aus: Konfiguration,
Request-freier Start, lokales Service-Protokoll, native Middleware-Sourcetests
oder ausgewählter Hostverkehr. Fehlende optionale Traefik-Binaries bleiben
Blocked-Prerequisites. Ein realer Hostclaim braucht die Result-/Event-/
Effective-Configuration-Artefakte des ausgewählten Laufs gemäß
[Tests und Nachweise](../testing-and-evidence.de.md).

## Betrieb und Fehlerbehebung

Service-Socket, Runtime-Roots, Component-Cache und Evidence-Roots bleiben
außerhalb des Checkouts und privat für den beabsichtigten lokalen Lauf.
Plugin-Load, UDS-Service-Start, Request-Mapping und Writer-Commit werden
getrennt diagnostiziert. Engine-Service-Control-Endpunkte oder
secret-haltige Konfiguration gehören nicht in eingecheckte Beispiele oder Logs.

## Grenzen und Kompatibilität

forwardAuth ist nur Kompatibilität und hat seine eigene request-orientierte
Grenze. Die ausgewählte native Middleware bleibt für P4 Safe evidence-
scoped; Strict Abort/Cancellation, First Byte vor EOS, vollständige
Response-Buffer-Eigenschaften, HTTP/2/HTTP/3 und CRS-Claims brauchen
dedizierte ausgewählte Artefakte.

## Verwandte Referenzen

- [Architektur](../architecture.de.md)
- [Konfiguration](../configuration.de.md)
- [Betrieb und Sicherheit](../operations-and-security.de.md)
- [Traefik-Konfigurationsreferenz](../../examples/traefik/configuration-reference.de.md)
