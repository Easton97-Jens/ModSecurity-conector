# Rust-HAProxy-SPOP-Agent und native HTX-Filter

**Sprache:** Deutsch | [English](README.md)

`haproxy_modsecurity_spoa` führt die vorhandene gemeinsame Core-Runtime auf einem
nativen Owner aus. Ein vollständiger SPOP-Request durchläuft P1/P2; ein erlaubter
Request liefert ein opakes `response_handle` für private MRC1-v3-P3/P4 auf
demselben ursprünglichen nativen Kontext. Alle Engine-Aufrufe laufen über die
native Anbindung und modsecurity-rs. Das optionale Feature `native-htx` stellt
einen nativen HTTP/1-Response-Companion-Filter bereit. Zusammen mit `native-engine`
liefert es auch den separaten direkten Engine-Pfad `haproxy-htx`. Vollständige
Profilabnahme und vollständige Migration bleiben offen.

## Start und Konfiguration

Mit den expliziten externen SDK- und Target-Verzeichnissen aus der
[Workspace-Anleitung](../README.de.md) bauen. Das ausgewählte getestete SDK ist
libModSecurity 3.0.19; die native Anbindung verlangt mindestens 3.0.18.

```ini
enabled=on
rules_file=/private/haproxy/modsecurity.conf
event_path=/private/haproxy/events.jsonl
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=safe
response_companion_pending_limit=64
response_companion_total_limit=128
response_companion_ttl=30000
```

```sh
MSCONNECTOR_HAPROXY_SPOP_RUN_ID=operator_run-1 \
  "$CARGO_TARGET_DIR/debug/haproxy_modsecurity_spoa" \
  --config /private/haproxy/runtime.conf \
  --listen 127.0.0.1:18190 \
  --companion-socket /private/haproxy/response.sock
```

Der private Socket-Parent muss bereits als absolutes, vom Owner kontrolliertes
0700-Verzeichnis bestehen. Core prüft Vorfahren, Eigentümer und Symlinks,
erstellt einen 0600-Socket, vergleicht tatsächliche Kernel-Peer-UID/GID mit der
effektiven Dienstidentität und entfernt nur den eigenen Socket-Inode. Das
Binding gelingt vor Bereitschaft oder Handle-Ausgabe. Peers mit anderer
Identität benötigen weitere Betriebsarbeit.

| Option | Bedeutung/Standard |
| --- | --- |
| `--config PATH` | Erforderliche gemeinsame Runtime-Konfiguration |
| `--listen ADDRESS` | Erforderlich: wörtlich `127.0.0.1`, Port ungleich null |
| `--companion-socket PATH` | Erforderlicher absoluter privater MRC1-Endpunkt |
| `--max-connections N` | SPOP-Sockets einschließlich wartender I/O/Healthchecks; Standard 16, Bereich 1..64 |
| `--io-timeout-ms N` | Budget für vollständiges SPOP-Lesen/Schreiben und Signal-Schonfrist; Standard 2000, Bereich 1..300000 |
| `--max-sessions N` | Angenommene TCP-/SPOP-Sitzungen bis zum Leerlaufen einschließlich Healthchecks; Standard 0/unbegrenzt |
| `--check-config` | Konfiguration und native Regeln laden/prüfen, dann beenden; benötigt `--config` |

Dies sind begrenzte Optionen für einen Owner, nicht der erhaltene C-Vertrag für
Worker, Standards und CLI. Runtime-Companion-Quoten behalten ihr Maximum 1024.
Die ausstehende Übernahme ist auf fünf Sekunden oder die kürzere konfigurierte
TTL begrenzt; ein Claim startet die konfigurierte TTL für den gesamten Kontext.
MRC1-Frame-I/O nutzt einen positiven `late_intervention_timeout`, sonst das
SPOP-I/O-Budget. Operator-Run-IDs bestehen aus höchstens 80 ASCII-Buchstaben/
Ziffern oder `._-`; SPOP-/HTTP-Felder können sie nicht auswählen. Statische oder
ausdrucksbasierte Transaktions-ID-Overrides werden abgelehnt: Die validierte
HAProxy-Unique-ID bleibt die ursprüngliche Transaktions-/Event-ID. Cores separat
erzeugte kanonische Kontext-ID und opakes Handle bleiben unverändert.
HTTP-Header behalten Namen und Werte; ein synthetischer Request-ID-Header wird
nicht eingefügt.

## Wire- und Ownership-Grenze

Der Dienst teilt den vorhandenen SPOP-2.0-Frame-/HELLO-/Sample-Decoder. Er
bewirbt keine Fragmentierung oder Pipelining-Fähigkeit. Frames enthalten höchstens
65536 Bytes, Request-IDs höchstens 63 und Targets höchstens 4095 Bytes. Echte
gesampelte Client-/Server-Endpunkte, HTTP-Version, Header, Body-Feld und exakte
`body_len` sind erforderlich. Binäre und textuelle Header-Samples müssen
übereinstimmen, wenn beide vorliegen. Nur vollständige HTTP/1.0-, HTTP/1.1- und
HTTP/2.0-Samples gelangen in die native Verarbeitung. HTTP/2 benötigt auch für
null Bytes Content-Length; leeres HTTP/1 darf darauf verzichten. Mehrdeutige
Längen, Transfer-Encoding und unvollständige Samples erhalten sperrende
Zulassungs-ACKs, ohne erfundene native Limits oder EOS.

ACKs behalten transaktionsbezogene `blocked`, `action`, `status`, `phase`,
`rule_id`, `redirect_url`, feste öffentliche `error`-Texte und optional
`response_handle`. Der ursprüngliche unbeanspruchte Kontext bleibt bis zum
vollständigen ACK-Schreiben geschützt. Teilweise/fehlerhafte/abgelaufene oder
abgebrochene Writes nehmen ihn mit tatsächlichem technischem Fehlergrund zurück;
ein bereits übernehmender Observer behält die Ownership. Kodierung, Einreihen
oder ACK-Schreiben belegt keinen HTTP-Status oder Client-Stopp durch HAProxy.
Nur der vertrauenswürdige MRC1-Peer kann auf diesem ursprünglichen Kontext ein
OUTCOME melden.

MRC1 verlangt P3 und COMMIT vor Body-Chunks/EOS. Die native angeforderte
Entscheidung bleibt erhalten: Eine gewöhnliche späte Regel bleibt ein
Deny-RESULT; erlaubtes Weiterlaufen unter Off/Safe wird separat durch ein
LogOnly-OUTCOME bestätigt. Das unveränderte kanonische Profil weist keine
Strict-Aktion nach Commitment aus, deshalb scheitert Strict vor Bereitschaft.
Natives Response-Reject hat sein eigenes erfolgreiches EOS-/Body-Limit-Flag und
nativen Status 403; ein LogOnly-OUTCOME wird auch unter Safe abgelehnt. Eine
ungültige Bestätigung verbraucht den Transport. RESULT oder Verbindungsende
belegen keinen physischen Abbruch.

SIGTERM/SIGINT stoppen die SPOP-Zulassung und lassen innerhalb der konfigurierten
Schonfrist leerlaufen. Verworfene Socket-Futures räumen aktive Kontexte vor dem
typisierten Shutdown ausstehender Kontexte auf. Frames, kopierte Endpunkttexte
und Handles werden beim Drop gelöscht. Registry-Zulassung, Ablauf und P5/Free
bleiben Core-Aufgaben, einschließlich tatsächlichem Ablehnungsgrund vor Cleanup
eines konsumierten Handoffs. Native Callbacks sind synchron und nicht hart
unterbrechbar.

## Nativer HTX-Response-Observer

Linux-`native-htx` erzeugt Deklarationen aus den exakt ausgewählten HAProxy-Headern
und tatsächlichen Build-Flags. Der aktuelle Overlay-Vertrag wählt 3.2.28.
Der Buildhelfer prüft Archivdigest, jedes Originalmitglied und die materialisierte
Quellkopie; er kopiert keinen Projekt-C-Filter und patcht keine Quelle.
Lizenz- und Header-Hinweise des ausgewählten SDK bleiben bei dessen Quellbaum.

Mit frisch entpacktem Originalarchiv, vorhandenem externem `BUILD_ROOT` der
Aufgabe sowie ausgewählten Rust-/Clang-Werkzeugen und externem Cargo-Cache:

```sh
python3 modsecurity-connectors/haproxy/tools/build-native.py \
  --source "$HAPROXY_SOURCE" --archive "$HAPROXY_ARCHIVE" \
  --build-root "$BUILD_ROOT/haproxy-rust"
```

Die Ausgabe muss neu, extern und unter `BUILD_ROOT` liegen. Native Make-Pfade
erlauben ASCII-Buchstaben, Ziffern und `/._-`; eigene C-ABI-/Compiler-/Make-/
Target-Overrides scheitern. Der Helfer baut `--no-default-features --features
native-htx`, linkt Rust statisch und erzeugt Quell-/Lock-/Compiler-/Artefaktbezug.
Ein Build-Review allein qualifiziert kein HTTP-Verhalten.

Den nativen Filter auf dem Frontend nach dem requestseitigen SPOE-Filter setzen:

```haproxy
filter modsecurity-htx response-companion-socket /private/haproxy/response.sock response-companion-uid 1000 response-companion-gid 1000 response-companion-timeout-ms 2000 phase4-mode safe
```

Beispiel-UID/GID durch die tatsächliche effektive Dienstidentität ersetzen. Diese
begrenzte Rolle verwendet dieselbe Identität für HAProxy und privaten Dienst,
den privaten 0700-Parent und echte Kernel-Credentials. Das Frontend muss weiterhin
die SPOP-Request-Prüfung senden, deren Sperrentscheidung umsetzen und ohne
vollständiges ACK sperrend scheitern. Die separat gelieferte On-Demand-Framework-Lane
enthält die getestete kombinierte Konfiguration in
[Framework-Draft-PR #307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307).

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

## Native direkte HTX-Engine

Mit explizitem `MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR` für das
geprüfte native SDK dem obigen Buildhelfer `--direct-engine` hinzufügen und ein
neues Buildverzeichnis verwenden. Das wählt `native-htx,native-engine`, linkt
das ausgewählte SDK mit explizitem Runpath und hält dessen geschützten
Bibliotheksdigest im Build-Review fest. Der Standardaufruf des Helfers bleibt
der reine Companion-Build.

Das direkte Frontend nutzt diese nativen Optionen:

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

## Prüfung und verbleibende Abnahme

Executable-SDK-Tests nutzen echtes Loopback-TCP/private UDS und libModSecurity
3.0.19. Sie prüfen P1/P2/Header/Identität, P3/P4 abhängig von einer nativen
P1-TX-Variable, Off/Safe/native Limits, Quoten/Ablauf/Erholung, Teilframes,
typisierten Cancel, Signal-Cleanup und unsicheren Start. Komponententests prüfen
echte Kernel-Credentials und deterministische teilweise ACK-Fehler, Deadlines
und Abbrüche mit der produktiven Delivery-Future und echtem SDK. Originale
Event-Verkettung, genau ein Cleanup und fehlende erfundene HTTP-Peer-Abbrüche
werden geprüft. Unabhängige Common-Hash-Neuberechnung und echte HTTP-Aktionen
von HAProxy bleiben separate Nachweise.

`haproxy_spop_request` bleibt ausdrücklich ein reiner Request-Diagnoseeintrag
für Kompatibilität. Er aktiviert dieses kanonische Companion-Profil nicht.
Vollständige native Direkt-HTX-/Host-/C-Peer-Prüfung, Betriebs-CLI-/
Konfigurations-/Standard-/Worker-Kompatibilität, sämtliche Host-/Protokoll-/
Versions-/Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-Prüfungen sowie
Multicore und Isolation hängender nativer Aufrufe bleiben erforderlich. Ein
Standard-Bibliotheksbuild aktiviert keine native Filterregistrierung.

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
