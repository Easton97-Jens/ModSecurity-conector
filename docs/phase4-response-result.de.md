# Was der Client sieht, wenn eine Phase-4-Regel anschlägt

**Sprache:** [English](phase4-response-result.md) | Deutsch

Phase 4 prüft den Response-Body. Eine Regel wie `phase:4,deny,status:403` kann
den Status nur ändern, solange noch kein Teil der Antwort weitergeleitet wurde.
Apache, NGINX, HAProxy und lighttpd folgen deshalb derselben Regel: **Eine
Antwort bis 64 KiB (65536 Bytes) wartet, bis Phase 4 entschieden ist.**

## Ergebnis nach Größe der Antwort

| Antwort | `safe` | `strict` | `off` (Voreinstellung) |
| --- | --- | --- | --- |
| Bis 64 KiB | Status oder Weiterleitung der Regel | Status oder Weiterleitung der Regel | Status oder Weiterleitung der Regel |
| Größer, ein Teil wurde schon weitergeleitet | Vollständige Antwort mit ursprünglichem Status; der Treffer wird protokolliert | Die Antwort wird abgebrochen | Die Antwort wird abgebrochen |

- Gezählt werden die Bytes des Bodys, egal ob das Backend eine
  `Content-Length`, Chunks oder am Ende einen Verbindungsschluss sendet.
- „Abgebrochen“ heißt: HTTP/1 schließt die Verbindung, HTTP/2 und HTTP/3
  setzen nur den betroffenen Stream zurück. Bereits gesendete Bytes lassen sich
  nicht zurückholen.
- Ohne `Content-Length` kann der Client schon alle Bytes des Bodys haben, wenn
  die Entscheidung fällt, denn das Ende der Antwort steht vorher nicht fest. Er
  erkennt trotzdem, dass die Antwort ungültig ist: Der letzte Chunk fehlt, der
  Stream von HTTP/2 oder HTTP/3 wird zurückgesetzt, oder HAProxy setzt die
  TCP-Verbindung einer Antwort zurück, die mit der Verbindung endet.
- Auch eine größere Antwort kann den Status der Regel erhalten, wenn der Host
  die ganze Antwort hat, bevor er das erste Byte weiterleitet. Beispiele sind
  eine statische Datei bei Apache und `server.stream-response-body = 0` bei
  lighttpd. Darauf ist kein Verlass.
- `off` schaltet die Prüfung nicht ab. Der Modus mildert die Entscheidung der
  Engine nur nicht ab.

Das Warten verzögert das erste Byte einer kleinen Antwort, bis die Antwort
vollständig ist. Es begrenzt nicht, was die Engine prüft. Das bleibt Aufgabe
von `SecResponseBodyLimit` und `SecResponseBodyLimitAction`, siehe
[Zuständigkeit für Body-Grenzen](phase4-mode-budget.de.md).

## Antworten, die nie zurückgehalten werden

Diese Antworten können lange offen bleiben und werden sofort weitergeleitet.
Für einen späten Treffer gilt die zweite Zeile der Tabelle.

- Medientypen `text/event-stream`, `application/grpc` samt Varianten und
  `multipart/x-mixed-replace`
- Zwischenantworten (`1xx`), Protokollwechsel und `CONNECT`
- NGINX: eine Backend-Antwort mit `X-Accel-Buffering: no`
- lighttpd: eine Backend-Antwort, die schrittweise Auslieferung verlangt

## Fehler, während eine Antwort zurückgehalten wird

| Ereignis | Status für den Client |
| --- | --- |
| Das Backend beendet seine Antwort zu früh | `502` |
| Der Connector oder die Engine scheitert | `500` |

Wurde das erste Byte schon weitergeleitet, wird die Antwort in beiden Fällen
abgebrochen.

## Einstellungen am Host

| Host | Einstellung |
| --- | --- |
| Apache | Keine |
| NGINX | Keine. `modsecurity_phase4_streaming_only on` schaltet das Warten ab |
| HAProxy | `tune.bufsize` auf mindestens `81920` setzen. Die zurückgehaltene Antwort wartet in diesem Puffer. Bei einem kleineren Wert startet HAProxy mit einer Warnung und gibt jede Antwort frei, die nicht hineinpasst |
| lighttpd | Keine; das Warten gilt bei jedem Wert von `server.stream-response-body` |

## Protokolle

| Protokoll zum Client | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| HTTP/1.1 | Ja | Ja | Ja | Ja |
| HTTP/2 | Ja | Ja | Ja | Ja |
| HTTP/3 | Bietet der Host nicht an | Ja | Ja, mit QUIC-Build | Bietet der Host nicht an |

Die Build-Voraussetzungen stehen in der README des jeweiligen Connectors:
[Apache](../connectors/apache/README.de.md),
[NGINX](../connectors/nginx/README.de.md),
[HAProxy](../connectors/haproxy/README.de.md),
[lighttpd](../connectors/lighttpd/README.de.md).
