# Rust-HAProxy-HTX-Filter

**Sprache:** Deutsch | [English](README.md)

Diese Crate behält HTX-Headmapping, die native direkte `haproxy-htx`-Engine und
die native Response-Companion-Schnittstelle. Der SPOP-/SPOA-Transport ist stillgelegt:
`haproxy_spop_request` und `haproxy_modsecurity_spoa` wurden ohne Alias oder
Fallbackhandler entfernt. Der aktuelle Migrationsumfang hat neun Profile; die
Stilllegung ist keine erfolgreiche SPOP-Abnahme. Vollständige HTX-Abnahme bleibt offen.

## Direkten HTX-Filter bauen

Explizite externe SDK-/Targetpfade aus dem
[Workspace-Leitfaden](../README.de.md) verwenden. `MODSECURITY_INCLUDE_DIR` und
`MODSECURITY_LIB_DIR` wählen das geprüfte libModSecurity3.0.19-SDK; die native
Bridge verlangt mindestens3.0.18. Mit unverändertem ausgewähltem HAProxy-Archiv/
Quellbaum und vorhandenen externen `BUILD_ROOT`-, Rust-/Clang- und Cargo-Werkzeugen:

```sh
python3 modsecurity-connectors/haproxy/tools/build-native.py \
  --source "$HAPROXY_SOURCE" --archive "$HAPROXY_ARCHIVE" \
  --build-root "$BUILD_ROOT/haproxy-rust"
```

Das aktuelle Overlay wählt HAProxy3.2.28. Der unveränderte Helfer prüft Archiv,
Originaleinträge und materialisierte Quellen, kopiert keinen Projekt-C-Filter
und patcht keine Upstreamquelle. SDK-Lizenz-/Headerhinweise bleiben erhalten.
Output muss neu, extern und unter `BUILD_ROOT` sein; native Make-Pfade erlauben
ASCII-Buchstaben, Ziffern und `/._-`. Eigene ABI-/Compiler-/Make-/Targetvorgaben
bleiben abgelehnt. Der direkte Build wählt `native-htx,native-engine`, expliziten
SDK-Runpath und Source-/Lock-/Compiler-/Artefaktbelege. `--direct-engine` bleibt
ein Kompatibilitätsalias; dieselbe direkte Engine wird ohne diese Option gewählt.
Es gibt keinen Observer-only-WAF-Buildfallback. Buildabnahme allein ist kein
HTTP-Nachweis.

## Direkte HTX-Konfiguration

Das eingecheckte [direkte HTX-Beispiel](examples/direct-htx.cfg) verwendet die
lokale Regelfixture des Frameworks und Loopback-Endpunkte. Vom Parent-Checkout
starten; für ein Deployment Fixture und Endpunkte ersetzen. Eine Konfigurations-
prüfung belegt keine HTTP-/Runtime-Abnahme.

```haproxy
global
    nbthread 1
# In einem HTTP-Frontend:
filter modsecurity-htx rules-file /private/haproxy/modsecurity.conf events-file /private/haproxy/events.jsonl phase4-mode safe
```

`rules-file` ist erforderlich; `events-file` ist optional und `phase4-mode` hat
den Standard `off`. Off/Safe werden angenommen. Strict wird anhand der
unveränderten Fähigkeit null des kanonischen Profils abgelehnt. Doppelte
Dateioptionen, fehlende Werte, unbekannte Optionen und gemischte Companion-/
Direktkonfiguration werden abgelehnt. Die letzte explizite gültige Phase-4-
Einstellung gilt. Der aktuelle direkte Owner verlangt tatsächlich
`global.nbthread=1`; diese Zulassungsgrenze gilt bis zur erforderlichen
Multicore-Implementierung und ersetzt sie nicht.

Das generierte ABI des ausgewählten Builds liefert Request-/Response-HTX-Sichten,
echte Frontend-Endpunkte und `stream.uniq_id`. Die Event-ID lautet
`haproxy-htx-<native-stream-id>`, unabhängig von Request-Headern. Das optionale
vertrauenswürdige `MSCONNECTOR_HAPROXY_HTX_RUN_ID` kennzeichnet vom Operator
ausgewählte Läufe. P1 bis P4 nutzen dieselbe ursprüngliche Core-Runtime-
Transaktion über modsecurity-rs; P1-TX-Variablen bleiben für P3/P4 verfügbar.
Core behält Policy, Zähler, Originalevents und P5-/Free-Ownership.
Konfigurationen und ausstehende Sitzungen halten ihre eigenen Regelsatz-
Lebenszeiten und teilen eine native Prozess-Engine. Native Handles bleiben
auf ihrem Owner-Thread; der produktive direkte Pfad startet keine Tokio-Runtime.

DATA wird einmal angeboten; nur echte End-Callbacks beenden Request-/Response-
Bodys. Direkte Request-Prüfung streamt Eingaben: Eine Anwendung kann vor einer
P2-Sperre Request-Bytes erhalten. Dieser Pfad verspricht kein Zurückhalten des
Requests. Header werden vor Response-Body-Weiterleitung konservativ versiegelt;
das allein belegt keinen Client-Write. Spätes Weiterlaufen unter Off/Safe nutzt
Cores vorhandene Policy; natives Reject bleibt auch unter Safe terminal,
einschließlich nach Commitment. Physische Host-Operationen gehen der Outcome-
Bestätigung voraus. Unbekannte unvollständige Ownership erzeugt einen
Connector-Fehler ohne erfundenen Client-Abbruch oder EOS. Native SDK-Ausführung
bleibt synchron; Deadlines, Prozess-Worker und Isolation hart hängender Aufrufe
benötigen weiterhin ihre eigene Implementierung und Abnahme.

## Beibehaltene Response-Companion-Schnittstelle

Der Response-Companion-Client bleibt im nativen Quellcode und der C-API. Der
Builder enthält immer die direkte native Engine; eine explizite Companion-
Konfiguration braucht weiterhin einen ursprünglichen Core-Kontext samt opakem
Handle eines kompatiblen privaten MRC1-Producers. Den stillgelegten Request-Dienst
liefert diese Crate nicht mehr. Dies ist kein eigenständiger Request-Prüfpfad. C-API, Peer-/
Ownership-Guards und Hostcallbacks bleiben. Ein Frontend mit bereits gültigem
Originalkontext kann die vorhandene Schnittstelle auswählen:

```haproxy
filter modsecurity-htx response-companion-socket /private/haproxy/response.sock response-companion-uid 1000 response-companion-gid 1000 response-companion-timeout-ms 2000 phase4-mode safe
```

Tatsächliche Producer-UID/GID, vorhandenen eigenen0700-Socketparent und passende
Kernel-Credentials verwenden. Ein fehlender Originalhandle/Producer ist kein
Fallback auf einen anderen Transport. Diese Stilllegung behauptet weder einen
Ersatzproducer noch eine neue kombinierte Hostqualifikation.

Der Observer übernimmt `txn.modsec.response_handle` mit Cores vorhandenem
MRC1-Client. Er erzeugt keine zweite Engine/Transaktion und keine Tokio-Runtime
in HAProxy. P3 liest nach Zwischenantworten die aktuelle HTX-Analyseposition;
leere Payload-Callbacks erfinden weder Bytes noch EOS. DATA wird einmal konsumiert;
echte End-/Reset-/Reply-/Detach-Callbacks erhalten oder beenden den ursprünglichen
Owner. Frühe Resets behalten ein ungenutztes P3-Handle; Resets nach P3 beenden es
ohne Wiederholung. Peer-Ownership verlässt vor reentranten Host-Operationen den
Kontext; Detach leert dessen Zeiger vor der Freigabe.

Header werden vor MRC1-Body-Verarbeitung konservativ an der Weiterleitungsgrenze
versiegelt; COMMIT allein belegt keinen Client-Write. Späte Off-/Safe-Regeln
laufen mit explizitem LogOnly-Outcome weiter. Authentifiziertes natives Reject
stoppt auch unter Safe den eigenen HTTP/1-Stream und die verbleibende Queue;
die Bestätigung folgt der tatsächlichen Host-Operation. Dies belegt weder TCP-RST
noch multiplexierten Stream-Reset. Die Backend-Runtime besitzt die Phase-4-Policy.
Der Filter akzeptiert Off/Safe und lehnt Strict passend zur unveränderten
Strict-Fähigkeit null ab. Reine Client-Builds lehnen `rules-file` ab; gemischte
Companion-/Direktoptionen und nicht unterstützte Request-Protokollversionen
scheitern sperrend.

Native MRC1-Aufrufe warten synchron innerhalb ihres Budgets auf dem HAProxy-Thread.
Vier parallele Fixture-Requests qualifizieren weder CPU-Worker noch Isolation
blockierender oder hart hängender Aufrufe.

## Prüfung und verbleibende Abnahme

HTX-Mapper-/native Komponententests und beide asynchronen Direct-Engine-SDK-Tests
bleiben erhalten. Ihr gemeinsamer Guard `NATIVE_SDK_TEST_OWNER.lock().await`
serialisiert weiterhin echte native Owner. Tokio und futuresfähiger Mutex
bleiben; die Tests werden nicht durch Mocks ersetzt. Nach der Stilllegung bestehen
mit physischem Rust1.100.1 alle3 Standard-Bibliothekstests (einschließlich beider
echten SDK-Tests), alle3 Mock-Bibliothekstests und strenges Clippy über alle Targets,
offline/locked. Core547/547 und die Neun-Profil-Registryprüfungen bestehen.
Komponentef677 besteht zusätzlich alle13 nativen HTX-/Engine-Featuretests,
strenges Feature-Clippy und einen frischen HAProxy3.2.28-Direct-SDK-Build ohne
das optionale --direct-engine-Flag. Frische HTTP-Host-/MSRV-Ergebnisse und die
Qualifikation von Main mit seiner zusätzlichen Envoy-Teständerung bleiben offen.
Der Standard-Bibliotheksbuild registriert weiterhin keinen nativen Filter.

Vollständige Direkt-/Companion-Host-, Protokoll-/Versions-, Konfigurations-/
Worker-, Reload-/Last- und Multicore-/Hard-Hang-Abnahme bleiben separate Arbeit.
Die folgenden quellgebundenen Beobachtungen bleiben historisch; sie
qualifizieren die geänderte Crate nicht.

## Historische kombinierte Transportbeobachtung

Dieses frühere kombinierte Request-/Response-Companion-Ergebnis gehört zu
seinen gespeicherten Producerquellen. Die Stilllegung wiederholt es nicht und
macht den stillgelegten Transport nicht zu einem Direct-HTX-Nachweis.

Die quellgebundene echte HTTP/1-Lane prüft 45 Requests/45 ursprüngliche native
Kontexte/220 unabhängig verifizierte Common-Events. Sie umfasst P1/P2-Sperre,
P3-Sperre/-Redirect, P1-TX-Variablen bis P3/P4, HEAD/204/304, getrennte und gemeinsam
eintreffende 100-Antworten, erste Client-Bytes vor Upstream-EOS, Off/Safe/natives
Reject, vier parallele Requests je gewöhnlichem Modus, SIGTERM bei aktivem Owner,
echte IPC-Deadline mit Erholung, Client-Reset und vorzeitig geschlossenen Upstream.
Fehler behalten ursprünglichen typisierten Grund und genau ein Cleanup ohne
erfundenes EOS/Outcomes. Prozesse, Origin-/Relay-Threads und private Sockets werden
entfernt. Diese begrenzten Fixtures qualifizieren keine vollständige Protokoll-/
Versions-/Fehler-/Lastmatrix.

## Historische direkte HTX-Originalfälle

Das datierte Ergebnis behält exakte Produceridentitäten, Zahlen und damalige
Scope-/Abnahmestände. Der damalige Nenner zehn Profile und die SPOP-Lücke sind
historisch; aktuell bleiben neun Profile und ausschließlich HTX erhalten.

### Zwei Original-P1-Fälle mit HAProxy 3.2.28 (2026-12-29)

Das Runtime-Produzentenpaar lautet Parent
`cbc0a6c23f6420417ed8f365f8f37ba7cba81e3c` / Framework
`8d2c8b241aab4b48babb9c9ed51b935878fd9a55`. Beide unveränderten Original-P1-
Fälle liefen mit frisch gebautem Stock-HAProxy 3.2.28 unter physischem Rust
1.100.1 und 1.90.0 sowie dem unveränderten libModSecurity-3.0.19-SDK über
modsecurity-rs. Je Compiler gibt es einen frischen Host und eine Rust-Staticlib,
die ausgewählten 3.2.28-ABI-/Headerflags, einen Preflight im selben Kontext und
eine tatsächliche SDK-Identitätsprobe; ELF-Produzentenmetadaten bestätigen den
ausgewählten Compiler.

| Physisches Rust | HTTP-Requests | Ursprüngliche native Transaktionen | Common-Events | Normale P5-Cleanups | Origin-Dispatches |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1.100.1 | 2 | 2 | 6 | 2 | 0 |
| 1.90.0 | 2 | 2 | 6 | 2 | 0 |
| Gesamt | 4 | 4 | 12 | 4 | 0 |

Die beiden Definitionen bleiben `deny_header_marker_403.yaml` und
`deny_with_alternative_status.yaml` unter
`tests/cases/no-crs-baseline/` des Frameworks. Originalregeln, Eingaben,
Erwartungen und YAML-Bytes sind unverändert. Regel 1100001 liefert HTTP 403 mit
Auditmeldung `no-crs phase-1 deny`; Regel 1100002 liefert HTTP 429 mit
`no-crs phase-1 alternative status`. Vorhandene Baseline-Preamble und
Auditmakros bleiben erhalten. Die vollständigen Clientbodys haben unter beiden
Compilern identische SHA256: 403 umfasst 93 Bytes mit
`0d3e98ca727fc1201b436170af5a63f23348aaf146a3ac6234f6c4da283e8b34`;
429 umfasst 117 Bytes mit
`ae138caf8767f7be2fe6f47f1663b0e2e28d903264707aa9b6f73bb7b223902c`.
Die Identität der Originalanfragen folgt aus unveränderter Quellserialisierung
und tatsächlichen Methoden-/URI-/Access-, nativen Transaktions- und
Regelbeobachtungen. Nur der erforderliche Standard-Host wird bei Fehlen ergänzt;
ein Korrelationsheader wird nicht hinzugefügt. Ein Paket- oder Syscalltrace wird
nicht behauptet.

Die unabhängige rein lesende Prüfung besteht mit Cutoff
2026-12-29T05:26:57.416879Z und Beleg-SHA256
`daf365827c9a6d0824e3142f64f8e63aade35b417c87ece30e9dab8320e3f9e5`.
Sie liest und prüft das Runtime-Belegmanifest mit 67 Dateien, 152027 Bytes und
SHA256 `132cb99c6af1953477b475e1cef27157a2f888521c05dfeffc9fb74032d6599c`,
einschließlich aller 12 originalen Common-Eventhashes und normaler Bereinigung.
Alle erfassten Host-/Controller-/Build-PIDs und Prozessgruppen, Originthreads,
vier TCP-Listener und die aktuelle private UDS-Wurzel sind ohne erzwungenes
Hostende entfernt. Ein separater früherer Setupaufruf behält Exit 2, null Hosts
und null HTTP-Requests; seine Korrektur ergänzte nur
`CONNECTOR_TEST_OUTPUT_ROOT`.

Damit sind diese beiden P1-Definitionen in vier HTTP/1-Ausführungen mit
`nbthread 1` qualifiziert. Gepuffertes P2, Strict, Multithreading, Reload, SPOP,
andere Hostversionen, native Heapgrenzen, Produktionsreife und vollständige
Profilabnahme bleiben offen; Coverage ist nicht gemessen. Die ältere Legacy-
Beobachtung mit 47 Fällen unter 3.2.26 ist keine neue 3.2.28-Qualifikation.
Die Gesamtabnahme der Migration bleibt 0/10. Spätere Dokumentationscommits sind
keine neuen Hostqualifikationen.
