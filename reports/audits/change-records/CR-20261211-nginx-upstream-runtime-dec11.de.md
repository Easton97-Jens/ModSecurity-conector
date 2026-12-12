# Change Record: CR-20261211-nginx-upstream-runtime-dec11

**Sprache:** [English](CR-20261211-nginx-upstream-runtime-dec11.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-nginx-upstream-runtime-dec11 |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation und Problemstellung

Die Dezember-Änderungen aus Upstream verbessern die NGINX-Anfrageprüfung und die Abbildung der Antwortheader. Dem Parent fehlten die Prüfung in Precontent, einzelne Abbildungen der abschließenden Headerfilter und die Initialisierung eines Redirect-Headerverweises.

## Akzeptanzkriterien

Der Precontent-Fallback nutzt die nativen Request-Phasen und behält die Transaktion beim asynchronen Lesen des Bodys. Er gibt terminale Ergebnisse an die Precontent-Phase weiter. Nach erfolgreicher Prüfung können weitere Handler laufen. Die abgebildeten Antwortheader folgen dem ausgewählten NGINX-Protokoll.

## Implementierungsentscheidung und Begründung

Der Fallback aus #442 nutzt die vorhandenen Request- und Cleanup-Grenzen des Parents. Übernommen werden außerdem die Headerabbildungen für HTTP 204 und HTTP/0.9 aus #414 und #417, der Server-Buildstring aus #416 und die Initialisierung des `Location`-Verweises aus #428.

## Geänderte Dateien

NGINX-Access-Pfad, gemeinsamer Transaktionskontext, Headerfilter und Modulregistrierung. Quellkarte und zweisprachiger Herkunftsnachweis dokumentieren die Upstream-Revisionen.

## Ausgeführte Befehle

Die C17-Kompilierung mit NGINX-1.31.8-Headern und dem installierten libModSecurity-SDK bestand. Eine C-Fixture kompilierte die produktiven Precontent- und HTTP-204-Funktionen und prüfte Anfragezuordnung, asynchronen Wiedereinstieg, terminale Statusweitergabe und die protokollspezifische Headerabbildung.

## Security-Auswirkung

Der Fallback erhält die Prüfung, wenn die NGINX-Access-Phase vor dem Connector endet. Die Antwortbehandlung bleibt im nativen Lifecycle. Regelergebnisse und technische Fehler folgen der bestehenden Ergebnisabbildung.

## Runtime-Evidence

Die C-Fixture prüft Lifecycle-Übergänge. Ein nativer Hostlauf liefert einen eigenen Nachweis.

## Bekannte Einschränkungen

Zwei optionale Framework-Fixtures kompilieren weder auf der Basis noch auf dem Kandidaten, weil in ihren extrahierten Funktionen `ngx_http_modsecurity_access_result` beziehungsweise `ngx_http_modsecurity_capture_error_page` fehlt.

## Verbleibende Risiken

Weitere Upstream-Änderungen an Headerlisten erfordern einen Abgleich mit der Headerzählung und den Sanity-Prüfungen des Parents.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige Lifecycle-Matrix erfordert die vorbereitete gepinnte Runtime. Lokale Kompilierung und Fixtures prüfen diese Änderung vor der CI auf dem exakten PR-Head.

## Finaler Diff- und Review-Status

Der Patch dokumentiert die übernommenen Upstream-Änderungen und die Grenzen der lokalen Prüfungen.
