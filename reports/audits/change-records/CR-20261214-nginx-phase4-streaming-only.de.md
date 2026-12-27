# Change Record: CR-20261214-nginx-phase4-streaming-only

**Sprache:** [English](CR-20261214-nginx-phase4-streaming-only.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-nginx-phase4-streaming-only |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation und Problemstellung

Der native NGINX-Connector kann freigegebene Antwort-Header bei kleinen lokalen Antworten zurückhalten, damit P4 vor der Ausgabe eingreifen kann. Dieses optionale Profil soll nicht auf P4 warten.

## Akzeptanzkriterien

Bei eingeschalteter Option werden freigegebene P3-Header direkt gesendet; ausgeschaltet bleibt das lokale Zurückhalten erhalten. Proxy-Ausgabe und P4-Inspektion bleiben unverändert.

## Implementierungsentscheidung und Begründung

Die geerbte Einstellung `modsecurity_phase4_streaming_only` gilt für HTTP, Server und Location und ist standardmäßig `off`. Sie beeinflusst nur die native Entscheidung zur Header-Ausgabe.

## Geänderte Dateien

Gemeinsamer NGINX-Header, Modul und Header-Filter; `docs/connectors/nginx{,.de}.md`; dieses Berichtspaar.

## Ausgeführte Befehle

C17-Syntaxprüfungen mit `-Werror` bestanden für beide geänderten Übersetzungseinheiten mit NGINX 1.28.0 und libModSecurity-Headern `1925753`. Die extrahierte Header-Funktion bestand drei C-Testfälle: Standard lokal, aktivierte Option lokal und Proxy. Auf dem ersten PR-Stand war `nginx-exact-head` erfolgreich.

## Security-Auswirkung

Keine Umgehung der Inspektion und keine Änderung der Phasenreihenfolge. Späte Ergebnisse im Safe- oder Strict-Modus folgen weiterhin der konfigurierten Regel; gesendete Bytes lassen sich nicht zurückholen.

## Runtime-Evidence

Der isolierte C-Test bestätigt nur den Ausgabepfad; kein lokaler Laufzeitnachweis an einem gelinkten Host.

## Bekannte Einschränkungen

Nur natives NGINX. Ein erfolgreicher Build oder Strukturlauf belegt das Verhalten auf dem Netzwerk nicht.

## Verbleibende Risiken

Den konfigurierten Modus an einem isolierten Host prüfen, bevor der Ausgabezeitpunkt als belegt gilt.

## Nicht ausgeführte Prüfungen mit Begründung

Lokal gab es keinen gelinkten NGINX-Lauf oder Netztest; geprüft wurde mit Header-Kompilierung und einem C-Test.

## Finaler Diff- und Review-Status

Draft-PR #550. Das zweisprachige Berichtspaar folgt jetzt dem kanonischen Schema; auf dem ersten Stand schlug eine unabhängige Direct-Chain-Prüfung des gepinnten Frameworks fehl.
