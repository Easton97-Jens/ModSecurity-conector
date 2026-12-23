# Rust-HAProxy-SPOP-Agent

**Sprache:** Deutsch | [English](README.md)

`haproxy_modsecurity_spoa` führt die vorhandene gemeinsame Core-Runtime auf einem
nativen Owner aus. Ein vollständiger SPOP-Request durchläuft P1/P2; ein erlaubter
Request liefert ein opakes `response_handle` für private MRC1-v3-P3/P4 auf
demselben ursprünglichen nativen Kontext. Alle Engine-Aufrufe laufen über die
native Anbindung und modsecurity-rs. Rust-HTX-Filter und vollständige Abnahme
mit echtem HAProxy bleiben offen.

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
Echte Rust-HTX-Callbacks, Host-/C-Peer-Prüfung, vollständige Betriebs-CLI-/
Konfigurations-/Standard-/Worker-Kompatibilität, sämtliche Host-/Protokoll-/
Versions-/Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-Prüfungen sowie
Multicore und Isolation hängender nativer Aufrufe bleiben erforderlich. Ein
kompiliertes natives Bibliotheksartefakt belegt keinen HTX-Filter.
