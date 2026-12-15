# Apache-Connector

**Sprache:** [English](apache.md) | Deutsch

## Aktueller Stand — 15.12.2026

🟡 **Gelb:** Der gepinnte HTTP/1.1-Basishostlauf vom 15.12.2026
bestand 2/2 ausgewählte Fälle. Ein getrennter Framework-Kandidat bestand 9/9 native HTTP/2-Wire-Fälle; dieser Adapter ist im Parent noch nicht gepinnt. Der zentrale
[Readiness-Bericht](../../reports/current/readiness.de.md) bleibt offen, weil
kein Sechs-Connector-Kernlauf bestand. Der [ausführliche Testbericht](../../reports/testing/2026-12-15-apache-test-results.de.md)
nennt ausgeführte Zahlen und Grenzen. Vollständige Chunked-Phase-2-
Backendbelege für alle Routen und die Inspektion komprimierter Antworten
bleiben offen.

## Hier beginnen

Apache verwendet ein direktes logisches Profil: `apache`, umgesetzt als
native httpd-Modulroute. Beginnen Sie mit den
[Apache-Beispielen](../../examples/apache/README.de.md), verwenden Sie zum
Kennenlernen der vollständigen P1–P4-Form bevorzugt `safe` und nutzen Sie
Root-Build-/Konfigurations-Targets statt einzelner lokaler Harness-Bausteine.

Response-Body-Verarbeitung und Late Intervention hängen vom realen
Host-Lifecycle ab. Ein Source-Level-Phase-4-Pfad oder eine Strict-Einstellung
beweist für sich allein keinen client-sichtbaren späten Abbruch.

## Überblick

Apache verwendet den ausgewählten Pfad <code>native-httpd-module</code>: ein
über APXS gebautes Apache-HTTPD-Modul mit Bindung an die öffentlichen
libmodsecurity-v3-APIs. Dieser Guide beschreibt nur den ausgewählten
HTTP/1.1-P1--P4-Kern. Er behauptet keine Produktionsreife, keine
CRS-Verifikation, keine vollständige HTTP/2-/HTTP/3-Abdeckung, keine
vollständige Matrix und keine Strict-Verifikation für jede Phase.

## Architektur und Ownership

Produktiver Quellcode liegt unter <code>connectors/apache/src/</code>;
Autotools-/APXS-Inputs und hostspezifischer Build-Kleber bleiben unter
<code>connectors/apache/</code>. Apache besitzt Konfigurationshooks und Merge,
Request-Hooks, Input-/Output-Filter, Log-Transaction-Behandlung,
Bucket-Brigades, APR-Lebensdauern und Host-Intervention-Mapping. Common liefert
connector-neutrale Konfigurations-, Parser-, Mapper- und Regelmetadaten sowie
payload-sichere Event-Primitiven; es besitzt keine Apache-Objekte.

| Lifecycle-Bereich | Ausgewählte Apache-Verantwortung | Grenze |
| --- | --- | --- |
| P1/P2 | Request-Metadaten mappen und Request-Bodies über den Inputpfad verarbeiten | Request-Body-Verarbeitung bei EOS abschließen |
| P3 | Response-Header vor der Commit-Grenze mappen | Ursprungs- und sichtbaren Statuskontext erhalten |
| P4 | Jeden begrenzten Daten-Bucket genau einmal anhängen und das normalisierte Präfix vor EOS sofort an den nächsten Filter weiterreichen | Nur das terminale EOS-Fragment wartet auf ein Phase-4-Finish; Next-Filter-Forwarding ist die Source-Commit-Grenze |
| Logging | Nur Metadaten enthaltende Events ausgeben und Transaktionszustand freigeben | Event-Payloads enthalten keine Response-Bodies |

### Request-Body vor dem Phase-2-Urteil

Im ausgewählten Streaming-Modus reicht der Input-Filter jeden inspizierten
Bucket sofort an seinen Leser weiter und schließt P2 bei End-of-Stream ab.
Ein konsumierender Handler wie <code>mod_proxy</code> kann daher Body-Bytes
vor dem P2-Urteil erhalten: ein P2-Block bricht den Request ab, aber bereits
weitergeleitete Buckets werden nicht zurückgeholt. Das Opt-in-Pre-Forward-
Verdict-Gate, das den Body bis zum P2-Ergebnis halten würde, existiert nur
als [Design](apache-phase-gate-plan.de.md) und ist nicht ausgeführt.
Blocking-Profile halten den Request-Body nicht vom Handler fern, bis dieses
Gate implementiert und in einem Host-Lauf verifiziert ist.

Jede erfolgreich erzeugte native <code>Transaction</code> gehört der primären
Apache-Anfrage, die sie erzeugt hat. Der Adapter veröffentlicht sie erst nach
erfolgreicher Erzeugung, registriert ein normales Cleanup am
<code>r-&gt;pool</code> dieser Anfrage und löscht die Owner-Notiz sowie den
nativen Pointer, bevor <code>msc_transaction_cleanup</code> ausgeführt wird.
Dies ist ein Lifecycle-Vertrag auf Quellcodeebene und kein Runtime-Nachweis.
Getrennte Top-Level-Anfragen auf einer Keepalive-Verbindung erhalten getrennte
Request-Pools und Transaktionen. Subrequests behalten ihre bestehende
absichtliche Wiederverwendung des primären Kontexts. Normale interne Redirects
und ErrorDocuments vor Output schlagen fail-closed fehl: Die Transaktion kann von Quell-URI,
Headern und Body nicht über die öffentliche libModSecurity-C-API sicher an eine
Target-Anfrage gebunden werden. Die einzige Ausnahme ist genau ein synchroner,
von Apache Core markierter lokaler ErrorDocument-Hop, während der Terminal-
Output-Guard <code>EMITTING</code> ist, mit Apache-Marker
<code>no_local_copy</code> und passendem unmittelbaren
Vorgängerstatus/<code>REDIRECT_STATUS</code>; der Guard weist einen zweiten Hop
ab.

## Build

Der [Apache-Compiler-Guide](../build/compilers/apache.de.md) beschreibt APXS,
libmodsecurity-Discovery, Build-Roots, Toolchain-Voraussetzungen und
Fehlerbehebung. Build- und Config-Load-Erfolg unterscheiden sich von
Verkehrsausführung. Code-lokale Source-Ownership und enge Harness-Hinweise
bleiben im [Apache-Source-Guide](../../connectors/apache/README.de.md).

## Konfiguration

Apache-Hostdirektiven werden vom Modul registriert und unterscheiden sich von
ModSecurity-Engine-Direktiven. Vollständige quellenbasierte Syntax, Defaults,
Kontexte, Merge-Regeln, Beispiele und Validierungshinweise stehen in der
[Apache-Konfigurationsreferenz](../../examples/apache/configuration-reference.de.md).

Off-, Safe-, Strict-, DetectionOnly- und Disabled-Profile werden nur für
ihren dokumentierten Zweck verwendet. <code>SecRuleEngine</code> ist eine
Engine-Einstellung und nicht identisch mit einer Apache-Connector-
Enable/Disable-Direktive.

## P1--P4-Lifecycle und spätes Verhalten

Das native Modul verarbeitet P1 bis P4 in seinen Host-Hooks und Filtern. P3
kann handeln, bevor die Response committed ist, wenn ausgewählter Case und
Hostzustand es erlauben. Die normale P4-Regelauswertung endet bei EOS über
einen progressiven Ausgabepfad: Jeder Response-Daten-Bucket wird genau
einmal angehängt, FLUSH und andere Apache-Metadaten vor EOS bleiben erhalten,
und das normalisierte Präfix vor EOS wird sofort an den nächsten Filter
weitergereicht. Der Filter hält keine vollständige Response-Brigade; nur das
terminale EOS-Fragment wartet auf den einmaligen Aufruf von
`msc_process_response_body` und die Late-Action-Auflösung.

Response-Inspektion hängt von Connector <code>modsecurity on</code>, dem
geladenen <code>SecRuleEngine</code>-Modus, <code>SecResponseBodyAccess</code>
und der MIME-Auswahl der Engine durch <code>SecResponseBodyMimeType</code> und
<code>SecResponseBodyMimeTypesClear</code> ab. Der Adapter hat keine eigene
MIME-Allowlist; er übergibt jeden vollständigen Daten-Bucket an die Engine,
die die Inspektionspolicy besitzt. Body-Zähler schützen Arithmetik und
Lifecycle-Zustand; sie beweisen keine Engine-Inspektion jedes angehängten Bytes.

Der Connector hat keine Body-Größenoption, keinen solchen Standardwert und
keinen Inspektionspräfix-Cap. Engine <code>SecResponseBodyLimit</code> und
<code>SecResponseBodyLimitAction</code> werden in den geladenen Regeln
konfiguriert. Das Safe-Beispiel setzt explizit 1048576 Byte (1 MiB) mit
<code>ProcessPartial</code>; dies ist eine beispielhafte Engine-Policy und
kein hartes Connector-Limit. Request-Inspektionslimits gehören ebenso zu
Engine <code>SecRequestBodyLimit</code>, <code>SecRequestBodyNoFilesLimit</code>
und <code>SecRequestBodyLimitAction</code>. Unabhängige Host-Ressourcenlimits
bleiben getrennt.

Ein beim Append erkanntes Engine-Body-Limit-<code>Reject</code> löst eine
einmalige Fehlerfinalisierung vor Weiterleitung der aktuellen Brigade oder
Append eines weiteren Buckets aus, auch vor Host-EOS. Dies ist kein
erfolgreicher EOS-Abschluss. Vor Commit kann der native Status die Response
beenden; nach Commit bricht der Filter die Verbindung in jedem Connector-Modus
ab, einschließlich Safe. Gewöhnliche späte Regelinterventionen verwenden die
gemeinsame Post-Commit-Policy. Ein Fehler kann ein bereits an den nächsten
Filter weitergereichtes Präfix nicht umschreiben.

`r->sent_bodyct` und `eos_sent` sind kein
Commit-Nachweis, weil Upstream-/Core-Pfade sie setzen können, bevor dieser
Filter Ausgabe freigibt. Der Next-Filter-Aufruf ist die monotone
Commit-Grenze des Source-Contracts; zusätzlich behält der Filter seinen
EOS-Release-Guard und Apaches `r->bytes_sent`-Metadaten.

Die normale P4-Regelauswertung erfolgt nicht pro Chunk, sondern endet bei EOS,
mit der oben beschriebenen Ausnahme für terminale Inspektionsfehler. Ein
progressiver P4-Pfad behauptet darum keinen verlässlichen Deny oder Redirect
vor Commit, nachdem ein Response-Präfix weitergereicht wurde; P3 bleibt der
Entscheidungspunkt vor dem Response-Header-Commit. Off bewahrt die native
Interventionsbehandlung ohne zusätzliche Late-Policy. Safe ordnet ein
disruptives EOS-Ergebnis als `log_only` zu und erhält die bereits
weitergereichte Response. Strict verwendet `abort_connection`. Source-Wiring
für diesen Abort beweist weiterhin keinen client-sichtbaren Abbruch.

| P4-Frage | Erforderliche Beobachtung |
| --- | --- |
| Regel beobachtet | Reale Host-Phase-4-Regelbeobachtung mit ausgewählter Regel/Profil |
| Progressives Präfix | Ein client-sichtbares erstes Byte vor Response-EOS, erhaltenes FLUSH/Metadaten und genau ein Append pro Daten-Bucket |
| P4-Deny vor Commit | Ein host-spezifischer Commit-Nachweis; dieser progressive Apache-Source-Path behauptet keinen nach einem weitergereichten Präfix |
| Safe Late Result | Angeforderte Aktion, tatsächliches <code>log_only</code>, unveränderter sichtbarer Status und Late-Flag |
| Strict Late Result | Tatsächliche Abort-Aktion und Host-/Client-Nachweis des aufgezeichneten Abbruchs |

## Tests und Nachweise

<code>make check-config-apache</code> prüft die ausgewählte Konfiguration,
<code>make full-lifecycle-apache</code> führt einen ausgewählten Lifecycle-Lauf
aus. Laufbezogene Result-, Assertion-, Hostlog- und nur Metadaten enthaltende
Phase-Event-Artefakte sind zu prüfen, statt Laufzeitverhalten aus Quelle oder
Build abzuleiten. Der fokussierte H1/H2-Evidence-Platzhalter ist
<code>ci/runtime/lifecycle/run-apache-phase4-response-regression.sh</code>;
erst nach der Ausführung wird dessen laufbezogene Ausgabe erfasst. Dieser Guide
behauptet keinen H1- oder H2-Pass, nur weil Source-Contract oder Runner
vorhanden sind.

Testmodell, Statusvokabular, Datenschutzregeln und Aggregatgrenzen stehen unter
[Tests und Nachweise](../testing-and-evidence.de.md).

## Betrieb und Fehlerbehebung

Apache läuft mit einem expliziten externen Build-/Runtime-/Evidence-Root;
Hostlogs und Regelinputs werden geschützt. Bei einem Konfigurationsfehler werden
zuerst APXS-/libmodsecurity-Discovery und die ausgewählte Config-Check-Ausgabe
geprüft. Bei einer P4-Frage sind Phase-Event und Commit-/EOS-Kontext vor der
Deutung eines HTTP-Status zu prüfen.

## Grenzen und Kompatibilität

Apache-v2-artige Namen sind nicht automatisch native Apache-v3-Connector-
Direktiven. Verwenden Sie die registrierte Modulsyntax und die vollständige
Referenz, statt eine Legacy-Direktive, Merge-Regel oder Ausdruckssyntax als
portabel anzunehmen. P4-Response-Body- und Post-Commit-Verhalten bleiben
evidence-gesteuert; ein Regelmatch, Quellzweig oder historische Matrix ist
keine Promotion. Der progressive Apache-Pfad ist eine begrenzte
Adapterübersetzung, kein generisches Connector-Buffering-Modell und keine
Behauptung eines client-sichtbaren späten Abbruchs.

## Verwandte Referenzen

- [Architektur](../architecture.de.md)
- [Konfiguration](../configuration.de.md)
- [Betrieb und Sicherheit](../operations-and-security.de.md)
- [Apache-Konfigurationsreferenz](../../examples/apache/configuration-reference.de.md)
